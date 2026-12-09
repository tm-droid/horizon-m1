# jport convert: Java mods to Rust by script

`jport convert <mod.jar>` turns a Java mod's bytecode into a Horizon native mod package with no AI and no hand
edits. The package is ordinary Rust source, so `horizon-launcher native-build` builds it like any native mod.
Players run only Rust. This page is the contract between the converter's parts; [jport.md](jport.md) covers
`plan`, `port` and `verify`.

## Parts

| Part | Where | Does |
|---|---|---|
| Reader | `tools/jport/jport_bytecode.py` | Class files with their `Code` (instructions, exception tables, constants, bootstrap methods), remapped to Mojang names by owner, name and descriptor (`jport_mappings.py`) |
| Translator | `tools/jport/jport_convert.py` | Bytecode → Rust, one module per class, plus `lib.rs` and `horizon-mod.toml` |
| Java runtime | `tools/jport/rust/jrt/` | The object model and the `java.*` classes mods use |
| Compat | `tools/jport/rust/compat/` | Minecraft, Fabric and common library classes (`net.minecraft.*`, `net.fabricmc.*`, configlib…) on `mod_api` |

The launcher builds a flat package with no path or build-script dependencies, so `convert` copies `jrt/` and the
compat modules the mod uses into the package (`src/jrt/`, `src/compat/`). Generated classes go to `src/gen/`.

## Coverage is explicit

Every reference the mod makes (class, method, field, `invokedynamic` bootstrap) must resolve to translated mod
code, `jrt` or `compat`. `jport convert --check <jar>` lists those that don't, without writing anything; `convert`
refuses while any remain. `plan` reports the same list per jar, so the missing classes across many mods are the
to-do list, most used first. Nothing is guessed: an unsupported instruction or class is an error naming it.

Each `compat` and `jrt` method declares the Java member it implements in a table
(`tools/jport/rust/coverage.json`: `"net/minecraft/world/item/ItemStack.getDamageValue()I": "compat::item::ItemStack::get_damage_value"`),
which the translator reads; tests keep the table and the Rust in step.

## Translation

- **Closed world.** All classes of the mod (and of bundled jars) are translated together; library classes are
  `jrt` or `compat`. So every subclass and every interface implementation is known at convert time.
- **Values.** `int`/`long`/`float`/`double`/`boolean`/`byte`/`char`/`short` → `i32`/`i64`/`f32`/`f64`/`bool`/`i8`/
  `u16`/`i16` with Java's arithmetic (wrapping, `jrt::math::idiv` for divide-by-zero and `MIN/-1`, Java float
  to int casts). References → `jrt::Ref` (`Option<Arc<dyn Object>>`: hooks run on several game threads, so
  objects are `Send + Sync`). Cycles leak (no tracing GC); mods are small.
- **Objects.** A class → a struct with its fields in `jrt::Field` (a lock held only for a get or set), its superclass embedded as the first field,
  and `impl jrt::Object` (class id, `as_any`). Virtual and interface calls dispatch through one generated trait
  per program, `gen::Dispatch`, with a method per distinct virtual signature; classes override what they declare.
  Calls whose owner is a `compat`/`jrt` class go straight to its Rust method.
- **Methods.** Each method body becomes a `loop { match pc { … } }` state machine over typed locals (stack slots
  get locals too, typed by a dataflow pass over the JVM verifier types), so any control flow translates.
  rustc optimises it.
- **Exceptions.** Every method returns `Result<T, jrt::Throw>`; `athrow` returns `Err`, calls use `?` unless the
  call is inside a try range, where the error jumps to the handler's pc after an `instanceof` check.
- **`invokedynamic`.** `LambdaMetafactory` → a generated struct capturing the arguments that implements the
  functional interface; `StringConcatFactory` → `jrt::string::concat` with the recipe.
- **Statics.** `<clinit>` runs once, on first use, through `jrt::ClassInit` per class, with the JVM's rules
  (a recursive request returns at once, other threads wait, a failure makes later uses throw `NoClassDefFoundError`).
- **Library → mod calls.** `jrt` and `compat` call mod objects (a lambda passed to `Stream.filter`, a Fabric
  listener) through `Object::call("owner.name(desc)", args)`, which generated classes implement for the
  interface methods they implement.
- **Not supported** (errors): reflection beyond `Class.getName`, threads and `synchronized` blocking, `Unsafe`,
  JNI, class loading, mixins whose target has no hook in `maps/mixin-targets.json`.

## Hooks

Mods register with Fabric events (`ItemTooltipCallback.EVENT.register(lambda)`) from their entrypoints. The
generated `lib.rs` has one `#[mod_api::horizon_mod] impl Hooks`: `register` runs the entrypoints
(`ModInitializer.onInitialize`, then `ClientModInitializer.onInitializeClient` on the client), which fill
`compat`'s listener lists; each hook method the used events need forwards to `compat` (`item_tooltip` →
`compat::fabric::item_tooltip::dispatch`), which turns Horizon's values into the Java ones (`ItemStack`,
`List<Component>`, `TooltipFlag`) and back. Settings libraries (configlib) map to Horizon settings.

## Milestone 1: Durability Tooltip 1.1.6 with no hand edits

5 classes, 16 KB. Needs: enums, `<clinit>`, lambdas, string concat, `Arrays.stream().filter().map().forEach()`,
`HashSet`, `String.split/trim/matches/equals`, `Integer.toString`, `Math.round(F)`, `Boolean`, `Supplier`,
slf4j `Logger`; `ItemStack.getDamageValue/getMaxDamage/isDamageableItem/isDamaged`, `TooltipFlag.isAdvanced`,
`Component.translatable`, `MutableComponent.withStyle/withColor`, `ChatFormatting`, `BuiltInRegistries.ITEM`,
`Identifier`, `FabricLoader.isModLoaded`, `ItemTooltipCallback`, configlib's `ConfigBuilders`/`IConfigBuilder`.
Done when: `jport convert <jar>` writes a package that `jport verify --cargo-check` accepts, its generated tests
pass, and the level-4 check in [jport.md](jport.md) shows the same lines as the hand port.

## Running it

```sh
python3 tools/jport/jport.py convert <mod.jar> --check          # resolve only; lists every missing reference, exit 1
python3 tools/jport/jport.py convert <mod.jar> [--out DIR] [--mc 1.21.11]
python3 tools/jport/jport.py verify jport-out.nosync/converted/<id>
```

The output (default `jport-out.nosync/converted/<id>/`) is a flat native-mod package: `horizon-mod.toml` (side from
fabric.mod.json `environment`), `Cargo.toml`, `assets/` and `data/` copied from the jar, `src/jrt/` and `src/compat/`
(copies of `tools/jport/rust/{jrt,compat}/src`), `src/lib.rs`, `src/gen/` (the emitter's output) and `PROVENANCE.md`
(jar sha256, licence, coverage tables used). `lib.rs` forwards every hook whose `trigger` member appears in the mod's
resolved references, taken from the `"hooks"` lists of the coverage tables; each signature must equal
`data/trait-signatures.json`. Only Fabric jars are supported; `Class::member` entrypoints are refused. The
converted package is local only unless the mod's licence allows redistribution.
