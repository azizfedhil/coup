# Coup room protocol v1

This is a sans-IO, host-authoritative JSON protocol. A caller supplies session-relative monotonic `now_ms`, moves packets between clients and the host, and polls at the time returned by `next_wakeup_ms()` or on its own cadence. Packets use `serde_json`; every packet has protocol version `v: 1`.

Client packets include `playerId` and a private seat `token`. Host packets have no recipient field: the transport addresses each `Outbound.to` separately. Host-only settings, kick, start, rematch, and close operations are method calls and cannot be expressed by a client packet.

## Messages

### Client to host

```json
{"v":1,"playerId":"p_0123456789abcdef","token":"0123456789abcdef0123456789abcdef","body":{"type":"join","name":"سامي"}}
```

```json
{"v":1,"playerId":"p_0123456789abcdef","token":"0123456789abcdef0123456789abcdef","body":{"type":"hello","lastSeq":12}}
```

```json
{"v":1,"playerId":"p_0123456789abcdef","token":"0123456789abcdef0123456789abcdef","body":{"type":"leave"}}
```

```json
{"v":1,"playerId":"p_0123456789abcdef","token":"0123456789abcdef0123456789abcdef","body":{"type":"command","cmdId":17,"phaseId":4,"cmd":{"type":"takeAction","action":"income","target":null,"taxRole":null}}}
```

`Join` is also the reconnect request for an existing ID and token. `Hello` asks for current state after a reconnect. `Leave` removes a lobby seat or hands an in-game seat permanently to a bot. `Command` includes a retry-stable ID and the phase the player saw.

### Host to client

The following examples use the same `{ "v": 1, "body": ... }` envelope. The addressed player is selected by the transport.

```json
{"v":1,"body":{"type":"welcome","you":"p_0123456789abcdef"}}
```

```json
{"v":1,"body":{"type":"joinRejected","reason":{"type":"roomFull"}}}
```

```json
{"v":1,"body":{"type":"lobby","lobby":{"seq":3,"code":"K7MQ4X","host":"p_0123456789abcdef","seats":[{"playerId":"p_0123456789abcdef","name":"سامي","isHost":true,"connected":true}],"settings":{"turnMinutes":2,"extended":true,"fillBots":false},"maxSeats":6}}}
```

```json
{"v":1,"body":{"type":"snapshot","snapshot":{"seq":4,"view":{"you":"p_0123456789abcdef","revision":0,"phaseId":1,"deadlineMs":null,"rolesInPlay":["duke","assassin","contessa","captain","ambassador"],"extendedMode":false,"thresholds":{"coup":7,"assassinate":3,"mustCoup":10},"players":[{"id":"p_0123456789abcdef","name":"سامي","isBot":false,"coins":2,"alive":true,"hand":[{"role":"duke","lost":false},{"role":"contessa","lost":false}]},{"id":"p_fedcba9876543210","name":"p_fedcba9876543210","isBot":true,"coins":2,"alive":true,"hand":[{"role":null,"lost":false},{"role":null,"lost":false}]}],"turnPlayer":"p_0123456789abcdef","deckCount":11,"bankCoins":46,"taxAssignments":[],"phase":{"type":"awaitingAction"},"waitingOn":["p_0123456789abcdef"],"actions":[{"action":"income","claim":null,"needsTarget":false,"cost":0,"enabled":true,"reason":null},{"action":"coup","claim":null,"needsTarget":true,"cost":7,"enabled":false,"reason":"notEnoughCoins"}]},"remainingMs":120000,"events":[],"away":[],"botDriven":[]}}}
```

The Snapshot example shows the full `GameView` shape, including the recipient-specific `actions` menu. Each action entry contains `action`, nullable `claim`, `needsTarget`, `cost`, `enabled`, and nullable `reason`. In a `response` phase, `youCanBlock` and `youCanDeflect` are booleans computed for this snapshot's recipient; older snapshots may omit these fields and decode them as `false`. `actions` also defaults to an empty list when decoding older snapshots. In a real snapshot, the host calls `GameState::view_for(Some(recipient))`, then sets `view.deadline_ms` to `null`; timers travel only in `remainingMs`.

```json
{"v":1,"body":{"type":"commandResult","cmdId":17,"outcome":{"type":"ok"}}}
```

```json
{"v":1,"body":{"type":"commandResult","cmdId":18,"outcome":{"type":"rejected","code":{"type":"stale"}}}}
```

```json
{"v":1,"body":{"type":"kicked"}}
```

```json
{"v":1,"body":{"type":"roomClosed","reason":{"type":"hostEnded"}}}
```

Join rejection values are `roomFull`, `gameStarted`, `badVersion`, `badName`, `badToken`, and `kicked`. Close reasons are `hostEnded` and `allPlayersLeft`. Rejection codes are `stale`, `notYourTurn`, `notAllowed`, `invalid`, `gameOver`, `noGame`, and local-only `noReply`. `CoupError` is never serialized to clients.

## Flows

### Join

1. The client sends `Join` with a locally generated player ID and seat token.
2. The host validates the name and room state. A new member receives `Welcome`, then the host broadcasts a fresh `Lobby` view to every member. An existing matching ID/token is reconnected and receives `Welcome` plus current state.
3. The host rejects an existing ID with a mismatched token, a kicked ID, an invalid name, a new join after start, or a full lobby with the corresponding `JoinReject` value.

Names are trimmed, whitespace is collapsed, control and bidi override/isolate characters are removed, and names are limited to 20 Unicode scalar values. Duplicate human names receive a numeric suffix if it still fits the limit. Room codes contain six characters from `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`.

### Command, retry, and deduplication

1. An in-game client sends one `Command` with `cmdId` and `phaseId`; it does not send a game state.
2. Until the result arrives, the client resends the identical packet every 1,500 ms, up to four sends total.
3. The host remembers the latest command ID and result per member. A repeated ID receives the stored result without applying again; a lower ID is ignored. The host passes `phaseId` to `GameState::apply`, mapping stale phases to `stale` and other engine errors to the protocol rejection codes.
4. If no result or phase change arrives after the retry limit, the client clears its in-flight state and reports the local-only `noReply` code.

### Reconnect and resync

1. A connected client that has heard nothing for five seconds sends `Hello` with its latest `lastSeq`.
2. The host ignores `lastSeq` and always returns a fresh complete `Lobby` or recipient-specific `Snapshot`. The transport does not need to retain deltas.
3. A new `Lobby` or `Snapshot` is applied only when its `seq` is greater than the client's latest applied sequence. Resync messages receive a new sequence number.

## Ordering, events, and privacy

- One room-wide `seq` orders every Lobby and Snapshot across games. One broadcast shares one sequence value across its recipients; a later broadcast or a targeted resync allocates a greater value. Sequence numbers do not reset on rematch.
- Every engine event gets a room-lifetime `no`. Snapshots carry at most the latest 16 events, oldest first. A client's first snapshot initializes its event cursor without replaying animations; later snapshots enqueue only event numbers above that cursor.
- Snapshots are complete for the addressed player but contain only `GameView`, recent public events, timer remainder, away IDs, and bot-driven IDs. No wire type contains `GameState`, the deck, or a full player hand.
- A host snapshot always has `view.deadlineMs: null`. Clients display time using `remainingMs - elapsed_since_snapshot`; they must not read the host's absolute engine deadline.
- All deadlines use milliseconds since the session's own monotonic start. Session methods do not read a clock. The driver may use `MonoClock`, poll every 100 ms, or schedule the earliest `next_wakeup_ms()`.

### Disconnect and bot takeover

- A disconnected in-game seat becomes bot-driven after 20,000 ms. The host uses `coup_core::bot::decide` and `suggested_delay_ms`; a `Hello` reconnect clears disconnect takeover and sends fresh state.
- A `Leave` during a game is permanent for that game: the bot continues to drive the seat. A `Hello` does not reverse this explicit leave.
- A disconnected non-host lobby member is removed after 30,000 ms. A host seat is not removed by lobby cleanup.

## Constants

| Constant | Value | Meaning |
|---|---:|---|
| `PROTOCOL_VERSION` | `1` | Packet compatibility version |
| `NAME_MAX_CHARS` | `20` | Cleaned name limit in Unicode scalar values |
| `BOT_FILL_TARGET` | `4` | Maximum seats filled for a bot quick game |
| `DISCONNECT_GRACE_MS` | `20_000` | In-game disconnect grace |
| `LOBBY_DISCONNECT_REMOVE_MS` | `30_000` | Lobby disconnect removal delay |
| `EVENT_WINDOW` | `16` | Events included in each snapshot |
| `CLIENT_RESEND_MS` | `1_500` | Command and Join retry interval |
| `CLIENT_MAX_TRIES` | `4` | Total sends for one command |
| `CLIENT_SILENCE_HELLO_MS` | `5_000` | Active-session resync interval |
| `JOIN_TIMEOUT_MS` | `20_000` | Maximum wait for a host response to Join |

## Desk-check walkthrough

These are source-level walkthroughs only; Stage 1 intentionally has no runtime check.

1. **Quick game:** `HostedRoom::quick_game` creates one host and requests bot fill with standard mode and the default two-minute turn. `plan_seating` adds three bots; `start` creates the engine state; the pump delivers a recipient-specific snapshot to the local client. `view.you` is the host ID, and `view_for(Some(host_id))` exposes that player's hand while hiding living opponents' cards.
2. **Lobby:** a new authenticated Join is cleaned and seated. Existing names are compared case-insensitively and suffixed; a seven-seat request gets `RoomFull`. A new identity joining after start gets `GameStarted`. `kick` records the removed ID, so its later Join gets `Kicked`.
3. **Command retry:** the first `cmdId` stores its outcome. The same ID returns that outcome without another `apply`; a lower ID is ignored. A stale phase becomes `RejectCode::Stale` through the `CoupError` mapping.
4. **Disconnect:** after `set_connected(id, false, t)`, `poll(t + 20_000)` changes the bot-driven set, schedules a bot for a waiting seat, and emits fresh snapshots to connected members. A valid `Hello` reconnect marks the member connected, clears the grace takeover, removes the bot schedule if no longer eligible, and sends fresh state.
5. **Privacy:** snapshot construction calls only `view_for(Some(id))`, clears its deadline, and copies the bounded public event queue and presence IDs. The session never encodes `GameState`; the engine view redacts other players' live cards and player-specific exchange/inspection details.
