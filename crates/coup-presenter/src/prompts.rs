//! Sheet builders: the phase → sheet → command contract.
//!
//! Every builder returns the view-model together with a parallel list of [`Act`]s, one per
//! button. `UiAction::Button(n)` is resolved against that same list, so the buttons the user
//! sees and the commands they send cannot drift apart.

use coup_core::{
    view::{
        ExchangeCardView, JesterTempView, PendingKindView, PoolEntryView, SocialistOptions,
    },
    Action, Command, GameView, LossReason, PhaseView, PlayerView, Role, SocialistGive,
    SocialistStage, Stage,
};

use crate::{
    common::{hue_of, is_alive, is_waiting_on, me_view, others_in_order, player_name, HUE_COUNT},
    content,
    events::action_title,
    input::{Nav, PendingChoice, SelectionState, UiAction},
    strings as s,
    vm::{
        ButtonKind, ProgressChipVm, PromptButtonVm, PromptItemKind, PromptItemVm, PromptKind,
        PromptVm,
    },
};

/// What a sheet button does when pressed.
#[derive(Clone, Debug)]
pub(crate) enum Act {
    /// Send this command to the host.
    Send(Command),
    /// Confirm the current selection (may advance a multi-step sheet).
    Confirm,
    /// Close the presenter-owned sheet.
    Cancel,
    /// Return to the previous step of a multi-step sheet.
    Back,
    /// Open the deflect target sheet.
    OpenDeflect,
    /// Leave the game screen.
    Nav(Nav),
}

/// A sheet view-model plus the action behind each of its buttons.
pub(crate) struct Built {
    pub vm: PromptVm,
    pub acts: Vec<Act>,
}

struct Btn {
    label: String,
    kind: ButtonKind,
    enabled: bool,
    row: u8,
    act: Act,
}

fn btn(label: impl Into<String>, kind: ButtonKind, row: u8, act: Act) -> Btn {
    Btn { label: label.into(), kind, enabled: true, row, act }
}

impl Btn {
    fn enabled_if(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}

struct Sheet {
    kind: PromptKind,
    title: String,
    context: Option<String>,
    role: Option<String>,
    glyph: Option<String>,
    hue: Option<usize>,
    items: Vec<PromptItemVm>,
    progress: Vec<ProgressChipVm>,
    buttons: Vec<Btn>,
    step: usize,
}

impl Sheet {
    fn new(kind: PromptKind, title: impl Into<String>) -> Self {
        Sheet {
            kind,
            title: title.into(),
            context: None,
            role: None,
            glyph: None,
            hue: None,
            items: Vec::new(),
            progress: Vec::new(),
            buttons: Vec::new(),
            step: 0,
        }
    }

    fn context(mut self, text: impl Into<String>) -> Self {
        self.context = Some(text.into());
        self
    }

    fn build(self) -> Built {
        let mut buttons = Vec::new();
        let mut acts = Vec::new();
        for button in self.buttons {
            buttons.push(PromptButtonVm {
                label: button.label,
                kind: button.kind,
                enabled: button.enabled,
                row: button.row,
            });
            acts.push(button.act);
        }
        Built {
            vm: PromptVm {
                kind: self.kind,
                title: self.title,
                context: self.context,
                role: self.role,
                glyph: self.glyph,
                hue: self.hue,
                countdown: None,
                items: self.items,
                progress: self.progress,
                buttons,
                step: self.step,
            },
            acts,
        }
    }
}

/// Builds the sheet that is open for the local player, if any.
pub(crate) fn build(sel: &SelectionState, view: &GameView) -> Option<Built> {
    let me = view.you.as_deref()?;
    if let PhaseView::GameOver { winner } = &view.phase {
        return Some(game_over(view, winner.as_deref()));
    }
    if !is_alive(view, me) {
        return None;
    }
    let waiting = is_waiting_on(view, me);
    match &view.phase {
        PhaseView::AwaitingAction => {
            if view.turn_player.as_str() != me {
                return None;
            }
            match &sel.pending {
                Some(PendingChoice::Target(action)) => {
                    Some(target_sheet(sel, view, me, Some(*action)))
                }
                Some(PendingChoice::TaxRole) => Some(tax_role_sheet(sel, view)),
                _ => None,
            }
        }
        PhaseView::Response { .. } => {
            if !waiting {
                return None;
            }
            if matches!(sel.pending, Some(PendingChoice::Deflect)) {
                return Some(target_sheet(sel, view, me, None));
            }
            response_sheet(view)
        }
        PhaseView::Loss { player, reason } => {
            if player.as_str() == me {
                Some(loss_sheet(sel, view, me, *reason))
            } else {
                None
            }
        }
        PhaseView::Exchange { player, keep, pool, .. } => match pool {
            Some(pool) if player.as_str() == me => Some(exchange_sheet(sel, pool, *keep)),
            _ => None,
        },
        PhaseView::EstateClaim { eliminated, coins, .. } => {
            if waiting {
                Some(estate_sheet(view, eliminated, *coins))
            } else {
                None
            }
        }
        PhaseView::ReactiveTax { amount, claimed_by, .. } => {
            if waiting && claimed_by.is_none() {
                Some(reactive_tax_sheet(*amount))
            } else {
                None
            }
        }
        PhaseView::Inspect { actor, target, revealed } => match revealed {
            Some(role) if actor.as_str() == me => Some(inspect_sheet(view, target, *role)),
            _ => None,
        },
        PhaseView::JesterSwap { actor, temps, .. } => match temps {
            Some(temps) if actor.as_str() == me => Some(jester_sheet(sel, view, me, temps)),
            _ => None,
        },
        PhaseView::SocialistShare { actor, stage, my_options, pool, must_keep, .. } => match stage {
            SocialistStage::Opponents => my_options.as_ref().map(socialist_give_sheet),
            SocialistStage::Actor => match pool {
                Some(pool) if actor.as_str() == me => {
                    Some(socialist_keep_sheet(sel, pool, *must_keep))
                }
                _ => None,
            },
        },
        PhaseView::GameOver { .. } => None,
    }
}

/// Alive opponents the local player may pick, in turn order, optionally excluding one player.
pub(crate) fn target_candidates<'a>(
    view: &'a GameView,
    me: &str,
    exclude: Option<&str>,
) -> Vec<(usize, &'a PlayerView)> {
    others_in_order(view, me)
        .into_iter()
        .filter(|(_, player)| player.alive && exclude != Some(player.id.as_str()))
        .collect()
}

/// The local player's live cards as (full-hand index, role).
pub(crate) fn live_hand(view: &GameView, me: &str) -> Vec<(usize, Option<Role>)> {
    match me_view(view, me) {
        Some(player) => player
            .hand
            .iter()
            .enumerate()
            .filter(|(_, card)| !card.lost)
            .map(|(index, card)| (index, card.role))
            .collect(),
        None => Vec::new(),
    }
}

/// The card chosen for the Loss sheet. Nothing is chosen automatically: a stale tap must never
/// be able to destroy a card, so the player always picks one explicitly.
pub(crate) fn effective_loss_pick(
    sel: &SelectionState,
    view: &GameView,
    me: &str,
) -> Option<usize> {
    let first = *sel.picked.first()?;
    if live_hand(view, me).iter().any(|(index, _)| *index == first) {
        Some(first)
    } else {
        None
    }
}

fn card_item(
    role: Option<Role>,
    detail: Option<String>,
    kind: PromptItemKind,
    key: usize,
    selected: bool,
) -> PromptItemVm {
    PromptItemVm {
        label: role.map_or_else(String::new, content::role_name),
        detail,
        role: role.map(|role| role.id().to_owned()),
        hue: None,
        coins: None,
        kind,
        selected,
        disabled: false,
        action: Some(UiAction::ToggleCard(key)),
    }
}

fn confirm_row(label: &str, enabled: bool) -> Btn {
    btn(label, ButtonKind::Primary, 0, Act::Confirm).enabled_if(enabled)
}

fn target_sheet(
    sel: &SelectionState,
    view: &GameView,
    me: &str,
    action: Option<Action>,
) -> Built {
    let exclude: Option<String> = if action.is_none() {
        match &view.phase {
            PhaseView::Response { actor, .. } => Some(actor.clone()),
            _ => None,
        }
    } else {
        None
    };
    let mut sheet = Sheet::new(PromptKind::Target, s::PICK_TARGET);
    sheet.context = match action {
        Some(action) => Some(action_title(action, view)),
        None => Some(s::DEFLECT_CONTEXT.to_owned()),
    };
    let mut chosen = false;
    for (index, player) in target_candidates(view, me, exclude.as_deref()) {
        let selected = sel.target.as_deref() == Some(player.id.as_str());
        chosen = chosen || selected;
        sheet.items.push(PromptItemVm {
            label: player.name.clone(),
            detail: None,
            role: None,
            hue: Some(index % HUE_COUNT),
            coins: Some(player.coins),
            kind: PromptItemKind::Player,
            selected,
            disabled: false,
            action: Some(UiAction::PickPlayer(player.id.clone())),
        });
    }
    sheet.buttons.push(confirm_row(s::CONTINUE, chosen));
    sheet.buttons.push(btn(s::CANCEL, ButtonKind::Normal, 0, Act::Cancel));
    sheet.build()
}

fn tax_role_sheet(sel: &SelectionState, view: &GameView) -> Built {
    let mut sheet = Sheet::new(PromptKind::TaxRole, content::action_title(Action::TaxAssignment))
        .context(s::PICK_ROLE);
    for role in &view.roles_in_play {
        sheet.items.push(PromptItemVm {
            label: content::role_name(*role),
            detail: None,
            role: Some(role.id().to_owned()),
            hue: None,
            coins: None,
            kind: PromptItemKind::Role,
            selected: sel.role == Some(*role),
            disabled: false,
            action: Some(UiAction::PickRole(*role)),
        });
    }
    sheet.buttons.push(confirm_row(s::CONTINUE, sel.role.is_some()));
    sheet.buttons.push(btn(s::CANCEL, ButtonKind::Normal, 0, Act::Cancel));
    sheet.build()
}

fn response_sheet(view: &GameView) -> Option<Built> {
    let PhaseView::Response {
        stage,
        kind,
        actor,
        claim,
        block_roles,
        responders,
        passes,
        block,
        deflect,
        you_can_block,
        you_can_deflect,
        ..
    } = &view.phase
    else {
        return None;
    };

    let mut title = player_name(view, actor);
    let mut role: Option<String> = None;
    let mut glyph: Option<String> = None;
    let mut claimant = actor.clone();
    match *stage {
        Stage::Action => match claim {
            Some(claimed) => {
                title = s::fill(
                    s::CLAIM_EVENT,
                    &[
                        ("name", player_name(view, actor)),
                        ("role", content::role_name(*claimed)),
                    ],
                );
                role = Some(claimed.id().to_owned());
            }
            None => {
                if let PendingKindView::Action { action, .. } = kind {
                    title = s::fill(
                        s::ACTION_EVENT,
                        &[
                            ("name", player_name(view, actor)),
                            ("action", action_title(*action, view)),
                        ],
                    );
                    glyph = match action {
                        Action::ForeignAid => Some(s::PLUS_TWO.to_owned()),
                        Action::Income => Some(s::PLUS_ONE.to_owned()),
                        _ => None,
                    };
                }
            }
        },
        Stage::Block => {
            if let Some(info) = block {
                title = s::fill(
                    s::BLOCK_EVENT,
                    &[
                        ("role", content::role_name(info.role)),
                        ("name", player_name(view, &info.blocker)),
                    ],
                );
                role = Some(info.role.id().to_owned());
                claimant = info.blocker.clone();
            }
        }
        Stage::Deflect => {
            if let Some(info) = deflect {
                title = s::fill(
                    s::DEFLECT_TITLE,
                    &[
                        ("deflector", player_name(view, &info.deflector)),
                        ("target", player_name(view, &info.target)),
                    ],
                );
                role = Some(Role::Contessa.id().to_owned());
                claimant = info.deflector.clone();
            }
        }
    }

    // At the Block stage the thing being challenged is the block itself, which always exists;
    // `claim` still holds the original action's claim there (often `None`, e.g. Foreign Aid).
    let challengeable = match *stage {
        Stage::Action => claim.is_some(),
        Stage::Block => block.is_some(),
        Stage::Deflect => claim.is_some() || deflect.is_some(),
    };

    let mut sheet = Sheet::new(PromptKind::Response, title);
    sheet.role = role;
    sheet.glyph = glyph;
    sheet.hue = Some(hue_of(view, &claimant));
    if challengeable {
        sheet.context = Some(s::CHALLENGE_HINT.to_owned());
        let command = if *stage == Stage::Block {
            Command::ChallengeBlock
        } else {
            Command::Challenge
        };
        sheet.buttons.push(btn(s::CHALLENGE, ButtonKind::Danger, 0, Act::Send(command)));
    } else if *you_can_block {
        sheet.context = Some(s::BLOCK_HINT.to_owned());
    }
    if *you_can_block {
        for blockable in block_roles {
            sheet.buttons.push(btn(
                s::fill(s::BLOCK_WITH, &[("role", content::role_name(*blockable))]),
                ButtonKind::Chip,
                1,
                Act::Send(Command::Block { role: *blockable }),
            ));
        }
    }
    if *you_can_deflect {
        sheet.buttons.push(btn(s::DEFLECT, ButtonKind::Chip, 1, Act::OpenDeflect));
    }
    sheet.buttons.push(btn(
        s::NO_OBJECTION,
        ButtonKind::Normal,
        0,
        Act::Send(Command::Pass),
    ));
    for responder in responders {
        sheet.progress.push(ProgressChipVm {
            name: player_name(view, responder),
            hue: hue_of(view, responder),
            done: passes.contains(responder),
        });
    }
    Some(sheet.build())
}

fn loss_sheet(sel: &SelectionState, view: &GameView, me: &str, reason: LossReason) -> Built {
    let context = match reason {
        LossReason::LostChallenge => s::LOSS_CHALLENGE,
        LossReason::CaughtBluffing => s::LOSS_BLUFF,
        LossReason::CaughtBluffingBlock => s::LOSS_BLOCK,
        LossReason::Assassinated => s::LOSS_ASSASSINATED,
        LossReason::Couped => s::LOSS_COUPED,
        LossReason::EstateInheritance => s::LOSS_ESTATE,
    };
    let pick = effective_loss_pick(sel, view, me);
    let mut sheet = Sheet::new(PromptKind::Loss, s::PICK_LOSS).context(context);
    for (index, role) in live_hand(view, me) {
        sheet.items.push(card_item(
            role,
            None,
            PromptItemKind::Card,
            index,
            pick == Some(index),
        ));
    }
    sheet.buttons.push(
        btn(s::LOSE_THIS, ButtonKind::Danger, 0, Act::Confirm).enabled_if(pick.is_some()),
    );
    sheet.build()
}

fn exchange_sheet(sel: &SelectionState, pool: &[ExchangeCardView], keep: usize) -> Built {
    let mut sheet = Sheet::new(
        PromptKind::Exchange,
        s::fill(s::EXCHANGE_KEEP, &[("n", keep.to_string())]),
    );
    for (index, card) in pool.iter().enumerate() {
        let source = if card.from_deck { s::FROM_DECK } else { s::FROM_HAND };
        sheet.items.push(card_item(
            Some(card.role),
            Some(source.to_owned()),
            PromptItemKind::Card,
            index,
            sel.picked.contains(&index),
        ));
    }
    sheet.buttons.push(confirm_row(s::CONTINUE, sel.picked.len() == keep));
    sheet.build()
}

fn estate_sheet(view: &GameView, eliminated: &str, coins: u32) -> Built {
    let mut sheet = Sheet::new(
        PromptKind::EstateClaim,
        s::fill(
            s::ESTATE_QUESTION,
            &[
                ("name", player_name(view, eliminated)),
                ("coins", coins.to_string()),
            ],
        ),
    )
    .context(s::ESTATE_CONTEXT);
    sheet.hue = Some(hue_of(view, eliminated));
    sheet.buttons.push(btn(
        s::CLAIM,
        ButtonKind::Primary,
        0,
        Act::Send(Command::EstateClaim { claim: true }),
    ));
    sheet.buttons.push(btn(
        s::NO_OBJECTION,
        ButtonKind::Normal,
        0,
        Act::Send(Command::EstateClaim { claim: false }),
    ));
    sheet.build()
}

fn reactive_tax_sheet(amount: u32) -> Built {
    let mut sheet = Sheet::new(
        PromptKind::ReactiveTax,
        s::fill(s::REACTIVE_TAX_QUESTION, &[("amount", amount.to_string())]),
    )
    .context(s::REACTIVE_TAX_CONTEXT);
    sheet.buttons.push(btn(
        s::CLAIM,
        ButtonKind::Primary,
        0,
        Act::Send(Command::ReactiveTax { claim: true }),
    ));
    sheet.buttons.push(btn(
        s::NO_CLAIM,
        ButtonKind::Normal,
        0,
        Act::Send(Command::ReactiveTax { claim: false }),
    ));
    sheet.build()
}

fn inspect_sheet(view: &GameView, target: &str, revealed: Role) -> Built {
    let mut sheet = Sheet::new(
        PromptKind::Inspect,
        s::fill(s::INSPECT_TITLE, &[("name", player_name(view, target))]),
    )
    .context(s::INSPECT_CONTEXT);
    sheet.role = Some(revealed.id().to_owned());
    sheet.hue = Some(hue_of(view, target));
    sheet.buttons.push(btn(
        s::LEAVE_CARD,
        ButtonKind::Normal,
        0,
        Act::Send(Command::InspectDecision { force_swap: false }),
    ));
    sheet.buttons.push(btn(
        s::SWAP_CARD,
        ButtonKind::Primary,
        0,
        Act::Send(Command::InspectDecision { force_swap: true }),
    ));
    sheet.build()
}

fn jester_sheet(
    sel: &SelectionState,
    view: &GameView,
    me: &str,
    temps: &[JesterTempView],
) -> Built {
    let first_step = sel.step == 0;
    let mut sheet = if first_step {
        Sheet::new(PromptKind::JesterSwap, s::JESTER_PICK_TEMP)
    } else {
        Sheet::new(PromptKind::JesterSwap, s::JESTER_REPLACE).context(s::JESTER_REPLACE_CONTEXT)
    };
    sheet.step = sel.step;
    if first_step {
        for (index, temp) in temps.iter().enumerate() {
            let source = if temp.from_deck { s::FROM_DECK } else { s::TARGET_CARD };
            sheet.items.push(card_item(
                Some(temp.role),
                Some(source.to_owned()),
                PromptItemKind::TempCard,
                index,
                sel.picked.contains(&index),
            ));
        }
        sheet.buttons.push(confirm_row(s::CONTINUE, sel.picked.len() == 1));
    } else {
        for (index, role) in live_hand(view, me) {
            sheet.items.push(card_item(
                role,
                None,
                PromptItemKind::Card,
                index,
                sel.picked.contains(&index),
            ));
        }
        sheet.buttons.push(confirm_row(s::CONTINUE, sel.picked.len() == 1));
        sheet.buttons.push(btn(s::BACK, ButtonKind::Normal, 0, Act::Back));
    }
    sheet.build()
}

fn socialist_give_sheet(options: &SocialistOptions) -> Built {
    let mut sheet = Sheet::new(PromptKind::Socialist, s::SOCIALIST_GIVE)
        .context(s::SOCIALIST_GIVE_CONTEXT);
    for (position, (_, role)) in options.cards.iter().enumerate() {
        sheet.items.push(card_item(
            Some(*role),
            None,
            PromptItemKind::Card,
            position,
            false,
        ));
    }
    if options.can_give_coin {
        sheet.buttons.push(btn(
            s::GIVE_COIN,
            ButtonKind::Primary,
            0,
            Act::Send(Command::SocialistGive { give: SocialistGive::Coin }),
        ));
    }
    sheet.build()
}

fn socialist_keep_sheet(sel: &SelectionState, pool: &[PoolEntryView], must_keep: usize) -> Built {
    let mut sheet = Sheet::new(
        PromptKind::Socialist,
        s::fill(s::SOCIALIST_KEEP, &[("n", must_keep.to_string())]),
    );
    for (index, entry) in pool.iter().enumerate() {
        sheet.items.push(card_item(
            Some(entry.role),
            None,
            PromptItemKind::Card,
            index,
            sel.picked.contains(&index),
        ));
    }
    sheet.buttons.push(confirm_row(s::CONTINUE, sel.picked.len() == must_keep));
    sheet.build()
}

fn game_over(view: &GameView, winner: Option<&str>) -> Built {
    let mut sheet = match winner {
        Some(id) => {
            let mut sheet = Sheet::new(
                PromptKind::GameOver,
                s::fill(s::WINNER, &[("name", player_name(view, id))]),
            );
            sheet.hue = Some(hue_of(view, id));
            sheet
        }
        None => Sheet::new(PromptKind::GameOver, s::LAST_STANDING),
    };
    sheet.context = Some(s::LAST_STANDING.to_owned());
    sheet.buttons.push(btn(s::NEW_GAME, ButtonKind::Primary, 0, Act::Nav(Nav::NewGame)));
    sheet.buttons.push(btn(s::HOME, ButtonKind::Normal, 0, Act::Nav(Nav::Home)));
    sheet.build()
}
