# StackChan as a body for Clank

**Not finished, and never tried on a robot.** This is the software for the robot itself. Clank would do the thinking on
your computer.

## Where it comes from

It starts from [my-botstack](https://github.com/fredericalix/my-botstack) by **Frédéric Alix**, copied from commit
[`074a452`](https://github.com/fredericalix/my-botstack/tree/074a4523df41a2c0b0d44f1c3de762f8e545e397) under the
[MIT license](LICENSE). The face in it comes from bloub by Jérémy Perret; see [the notices](THIRD_PARTY_NOTICES.md).

The first commit here holds his files unchanged. Clank's changes come after it, so the history shows who wrote what.

Left out: his server, the camera, the head motors, the second board, his tools and his documentation.

Two sound libraries from Espressif are downloaded when you build. They may be used only on Espressif chips.
