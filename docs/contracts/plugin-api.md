# Plugin and content contract

`talus-contract` is the only crate a content plugin may depend on. A plugin registers handlers with the server through `PluginRegistrar` and receives a `PluginContext` for read-only world access and player messages. The contract follows ADR-004 (service boundaries) and ADR-005 (SQLite on EBS).

## Rules the contract enforces

- The tick never waits on the dialogue service or the model.
- A plugin never stores state outside the world volume or the lease registry.
- The world is read-only to a plugin; writes happen only through the game server.
- A contract change is additive unless an ADR says otherwise.
- A plugin depends on `talus-contract` and nothing else from this workspace.

## Core types

| Type | Definition | Meaning |
|---|---|---|
| `PlayerId` | `pub struct PlayerId(pub u64)` | Server-assigned player identifier; `Copy`. |
| `TickNumber` | `pub struct TickNumber(pub u64)` | Server tick counter; `Copy`. |
| `BlockPos` | `pub struct BlockPos { pub x: i32, pub y: i32, pub z: i32 }` | Block coordinates; `Copy`. |
| `BlockKind` | `pub struct BlockKind(pub u16)` | Opaque block type identifier; `Copy`. |

## Events

`GameEvent<'a>` is what a plugin may observe. Every variant carries the acting player.

| Variant | Fields |
|---|---|
| `PlayerJoin` | `player: PlayerId` |
| `PlayerLeave` | `player: PlayerId` |
| `Chat` | `player: PlayerId`, `message: &'a str` |
| `BlockBreak` | `player: PlayerId`, `position: BlockPos` |
| `BlockPlace` | `player: PlayerId`, `position: BlockPos` |

## Hooks

### `Plugin`

```rust
pub trait Plugin {
    fn name(&self) -> &'static str;
    fn register(&mut self, registrar: &mut dyn PluginRegistrar);
}
```

The server calls `register` once. `name` is the plugin's stable identifier.

### `EventHandler`

```rust
pub trait EventHandler {
    fn on_event(&mut self, event: &GameEvent<'_>, context: &PluginContext<'_>);
}
```

Worked example: echo every chat line back to its sender.

```rust
struct ChatEcho;

impl talus_contract::EventHandler for ChatEcho {
    fn on_event(&mut self, event: &talus_contract::GameEvent<'_>, context: &talus_contract::PluginContext<'_>) {
        if let talus_contract::GameEvent::Chat { player, message } = event {
            context.players().send_message(*player, message);
        }
    }
}
```

### `TickHook`

```rust
pub trait TickHook {
    fn on_tick(&mut self, tick: TickNumber, context: &PluginContext<'_>);
}
```

Worked example: count ticks without touching the world or the network.

```rust
struct TickCounter {
    seen: u64,
}

impl talus_contract::TickHook for TickCounter {
    fn on_tick(&mut self, tick: talus_contract::TickNumber, _context: &talus_contract::PluginContext<'_>) {
        self.seen = tick.0;
    }
}
```

### `CommandHandler`

```rust
pub trait CommandHandler {
    fn on_command(
        &mut self,
        invocation: &CommandInvocation<'_>,
        context: &PluginContext<'_>,
    ) -> CommandResult;
}
```

Worked example: reply to `/sample`.

```rust
struct SampleCommand;

impl talus_contract::CommandHandler for SampleCommand {
    fn on_command(
        &mut self,
        invocation: &talus_contract::CommandInvocation<'_>,
        context: &talus_contract::PluginContext<'_>,
    ) -> talus_contract::CommandResult {
        context.players().send_message(invocation.player, "sample command handled");
        talus_contract::CommandResult::Handled
    }
}
```

## Registration

`PluginRegistrar` is implemented by the server. A plugin can register three things:

| Method | Signature |
|---|---|
| `on_event` | `fn on_event(&mut self, handler: Box<dyn EventHandler>)` |
| `on_tick` | `fn on_tick(&mut self, hook: Box<dyn TickHook>)` |
| `command` | `fn command(&mut self, spec: CommandSpec, handler: Box<dyn CommandHandler>)` |

## Commands

| Type | Definition |
|---|---|
| `CommandSpec` | `{ pub name: &'static str, pub description: &'static str, pub usage: &'static str }` |
| `CommandInvocation<'a>` | `{ pub player: PlayerId, pub arguments: &'a [&'a str] }` |
| `CommandResult` | `Handled`, `Unknown`, `Failed(&'static str)` |

A command name is owned by the plugin that registers it. The contract does not define duplicate handling; that belongs to the server's registrar implementation, with additive changes only.

## Service handles

A plugin reaches the server only through `PluginContext`.

| Handle | Method | Limits |
|---|---|---|
| `WorldView` | `fn block_at(&self, position: BlockPos) -> BlockKind` | Read-only. There is no write method in the contract. |
| `PlayerMessenger` | `fn send_message(&self, player: PlayerId, message: &str)` | Chat text only; no state is stored. |
| `PluginContext` | `new(world, players)`, `world()`, `players()` | Borrowed for the duration of one handler call. |

## What a plugin may never touch

- The world volume, the lease registry, or any file path.
- The game tick's timing: a handler must not block the tick.
- The dialogue service or the model from inside a tick hook.
- Any crate of this workspace other than `talus-contract`.
- A new event, command field or handle without an additive contract change.

## Compile proof

`plugins/sample-plugin` is a test-only crate with exactly one dependency, `talus-contract`. Its test `sample_plugin_depends_only_on_the_contract_crate` reads the crate manifest and asserts that the dependency list contains only `talus-contract`. The plugin itself registers an event handler, a tick hook and a command through the contract.
