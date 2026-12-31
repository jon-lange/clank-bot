# The sound of my-botstack, a copy

This is `bridge/src/audio.rs` from [fredericalix/my-botstack](https://github.com/fredericalix/my-botstack), commit
`074a4523df41a2c0b0d44f1c3de762f8e545e397`, by Frédéric Alix, under the [MIT License](LICENSE). It packs sound for a
StackChan and shapes a voice for its small speaker.

Changed: one line, `pub use opus;`, so that Clank uses the same version of the Opus library. `Cargo.toml` is our own and
asks for version 0.4 of the `opus` package instead of 0.3. `rustfmt.toml` keeps our formatter away.
