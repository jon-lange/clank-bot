# Third-party notices

## bloub

The face in `components/botstack/face/`: its expression poses, animation timings and the wander and blink model are
derived from bloub by Jérémy Perret, <https://github.com/jeremy-prt/bloub>.

```
MIT License

Copyright (c) 2026 Jérémy Perret

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Downloaded when you build

These are not in this repository. Each keeps its own license, which comes with the download.

- [esp-sr](https://components.espressif.com/components/espressif/esp-sr/versions/2.3.1), which removes the echo, and
  [esp_audio_codec](https://components.espressif.com/components/espressif/esp_audio_codec/versions/2.4.1), which packs
  the sound, are closed libraries from Espressif. **They may be used only on Espressif chips.** StackChan has one.
- The other parts are listed with their exact versions in `dependencies.lock`.
