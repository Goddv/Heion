# Third-party software

Heion itself is licensed under the [Mozilla Public License 2.0](LICENSE). It
is built from, and its packages include, work by many other people. This file
lists the larger pieces and their licences. Each one remains under its own
licence; nothing here changes those terms.

## Compiled into Heion

| Component | What it is for | Licence |
| --- | --- | --- |
| [Servo](https://servo.org), through [Heion's fork](https://github.com/Goddv/servo) | The web engine | MPL-2.0 |
| [Stylo](https://github.com/servo/stylo) | CSS styling, shared with Firefox | MPL-2.0 |
| [SpiderMonkey](https://spidermonkey.dev) (through `mozjs`) | JavaScript on web pages | MPL-2.0 |
| [QuickJS-ng 0.18.0](https://github.com/quickjs-ng/quickjs), bundled by `rquickjs-sys` | JavaScript for extension popups, background pages and workers | [MIT](#extension-runtime) and [Unicode-3.0](#quickjs-unicode-tables) |
| [rquickjs 0.15.0](https://github.com/DelSkayn/rquickjs) (`rquickjs`, `rquickjs-core` and `rquickjs-sys`) | Rust bindings for QuickJS-ng | [MIT](#extension-runtime) |
| [relative-path 2.1.0](https://crates.io/crates/relative-path/2.1.0) | Resolve packaged JavaScript module paths | [MIT](#extension-runtime) or Apache-2.0 |
| [Taffy 0.17.0](https://github.com/DioxusLabs/taffy) | Flexbox and grid layout for extension popups | [MIT](#extension-runtime) |
| [egui](https://github.com/emilk/egui) | The browser's own interface | MIT or Apache-2.0 |
| [Rune](https://github.com/anomalyco/rune/tree/0bead50b2020cd274365fc88b8ea5d626fec5fc4) (`rune-motion` and `rune-alloc`) | Spring animation for the active tab marker | MIT |
| [Sonora 0.3.0](https://crates.io/crates/sonora/0.3.0) | Audio echo cancellation for calls | [BSD-3-Clause](#sonora) |
| [ropus 0.14.0](https://crates.io/crates/ropus/0.14.0) | Opus call audio | [BSD-3-Clause](#ropus) |
| [html5ever](https://crates.io/crates/html5ever) | Parse extension popups and background pages | MIT or Apache-2.0 |
| [zip](https://github.com/zip-rs/zip2) | Read extension archives in memory | [MIT](#zip) |
| [prost](https://github.com/tokio-rs/prost) | Read Chrome package headers | Apache-2.0 |
| [Brave adblock 0.14.0](https://docs.rs/crate/adblock/0.14.0/source/) | Network and cosmetic filter matching | [MPL-2.0](LICENSE) |
| [winit](https://github.com/rust-windowing/winit) | Windows and input | Apache-2.0 |
| [rustls](https://github.com/rustls/rustls) and [aws-lc-rs](https://github.com/aws/aws-lc-rs) | TLS | Apache-2.0, ISC and MIT |
| Other Rust crates | See `Cargo.lock` | Each crate's own; all permissive (see below) |

Every Rust dependency's licence is checked on each pull request by
[`cargo deny`](https://github.com/EmbarkStudios/cargo-deny) against the allow
list in [`deny.toml`](deny.toml): Apache-2.0, BSD, BSL-1.0, CC0, CDLA-Permissive,
ISC, MIT, MPL-2.0, OFL-1.1, the Ubuntu Font Licence, Unicode-3.0, the Unlicense
and Zlib. To list the licence of every crate in a build:

```bash
cargo tree --format '{p} {l}' --prefix none | sort -u
```

## EasyList and EasyPrivacy

Heion bundles [EasyList](https://easylist.to/easylist/easylist.txt) and
[EasyPrivacy](https://easylist.to/easylist/easyprivacy.txt) by
The EasyList authors (https://easylist.to/). The lists are compressed and
compiled together for offline use. The lists and the resulting filter data
are distributed under [Creative Commons Attribution-ShareAlike 3.0
Unported](https://creativecommons.org/licenses/by-sa/3.0/). See the
[upstream licence](https://easylist.to/pages/licence.html) and the
[snapshot and build information](https://github.com/Goddv/Heion/tree/main/assets/filter-lists).

## Shipped beside Heion in its packages

| Component | Where | Licence |
| --- | --- | --- |
| [GStreamer](https://gstreamer.freedesktop.org) and its plugins | Audio and video, on every platform | LGPL-2.1-or-later |
| [libnice](https://libnice.freedesktop.org/) | ICE connection setup for WebRTC | LGPL-2.1-or-later or MPL-1.1 |
| [libSRTP](https://github.com/cisco/libsrtp) (libsrtp2) | Secure RTP in GStreamer | BSD-3-Clause |
| [usrsctp](https://github.com/sctplab/usrsctp) | SCTP transport for WebRTC data channels in GStreamer | BSD-3-Clause with additional notices below |
| [FFmpeg](https://ffmpeg.org), through gst-libav | Video decoding on macOS and Windows; on Linux it comes from your distribution | LGPL-2.1-or-later |
| [dav1d](https://code.videolan.org/videolan/dav1d) | AV1 decoding on Windows | BSD-2-Clause |
| [Sparkle](https://sparkle-project.org) | Updates on macOS | MIT |
| [Noto Sans JP](https://fonts.google.com/noto/specimen/Noto+Sans+JP) | Japanese text in the interface | SIL Open Font License 1.1 |
| [Phosphor Icons](https://phosphoricons.com) | Interface icons | MIT |
| [Web Animations polyfill](https://github.com/web-animations/web-animations-js) 2.3.2 | Fills gaps in the engine's Web Animations support | Apache-2.0 |

GStreamer and FFmpeg are dynamically linked libraries, kept as separate files
inside the app, so they can be replaced with other builds of the same version.
Their source code is available from the projects linked above; Heion builds
GStreamer from the release tarballs named, with checksums, in
`scripts/build-gstreamer-linux.sh`, takes the official builds on macOS and
Windows, and applies one patch, [`patches/gstreamer/`](patches/gstreamer/), for
Media Source Extensions.

The licence texts are below and in [`assets/licenses/`](assets/licenses/). Every
package carries them, with Heion's own licence and this file: in the app's
`Contents/Resources` folder on macOS (with Sparkle's licence beside them),
in `/usr/share/licenses/heion/` on Linux, and beside `Heion.exe` on Windows.
`LGPL-2.1.txt` covers GStreamer, FFmpeg and libnice.

## Rune

The following licence covers `rune-motion` and `rune-alloc`.

```text
MIT License

Copyright (c) 2026 Anomaly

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

## Extension libraries

### Extension runtime

The following MIT licence covers QuickJS-ng, its Rust bindings, Taffy and
`relative-path`. The Unicode tables in QuickJS-ng carry a separate notice.

```text
MIT License

QuickJS-ng
Copyright (c) 2017-2026 Fabrice Bellard
Copyright (c) 2017-2024 Charlie Gordon
Copyright (c) 2023-2026 Ben Noordhuis
Copyright (c) 2023-2026 Saúl Ibarra Corretgé

Additional QuickJS-ng source notices
Copyright (c) 2016-2017 Fabrice Bellard
Copyright (c) 2017-2025 Charlie Gordon
Copyright (c) 2023 Marcin Kolny

rquickjs, rquickjs-core and rquickjs-sys
Copyright (c) 2020 Mees Delzenne
Copyright (c) 2025 Rquickjs Contributors

Taffy
Copyright (c) 2018 Visly Inc.
Copyright (c) 2026 Taffy Authors

relative-path
Copyright (c) 2014 The Rust Project Developers
Copyright 2012-2015 The Rust Project Developers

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

### QuickJS Unicode tables

```text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2026 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
```

### zip

```text
The MIT License (MIT)

Copyright (c) 2014 Mathijs van de Nes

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

## WebRTC libraries

### ropus

```text
Copyright 2001-2023 Xiph.Org, Skype Limited, Octasic,
                    Jean-Marc Valin, Timothy B. Terriberry,
                    CSIRO, Gregory Maxwell, Mark Borgerding,
                    Erik de Castro Lopo, Mozilla, Amazon

Copyright (c) 2026 Martin Davidson (Rust port additions)

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

- Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER
OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

Opus is subject to the royalty-free patent licenses which are
specified at:

Xiph.Org Foundation:
https://datatracker.ietf.org/ipr/1524/

Microsoft Corporation:
https://datatracker.ietf.org/ipr/1914/

Broadcom Corporation:
https://datatracker.ietf.org/ipr/1526/
```

### Sonora

The following notice covers Sonora and its audio processing crates.

```text
Copyright (c) 2011, The WebRTC Project Authors. All rights reserved.
Copyright (c) 2016, Arun Raghavan and contributors. All rights reserved.
Copyright (c) 2026, dignifiedquire. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

  * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.

  * Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in
    the documentation and/or other materials provided with the
    distribution.

  * Neither the name of Google nor the names of its contributors may
    be used to endorse or promote products derived from this software
    without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### libnice

Collabora Ltd. and Nokia Corporation developed the original Nice GLib ICE
library. The project credits Dafydd Harries, Rémi Denis-Courmont, Kai Vehmanen
and Youness Alaoui. Heion distributes libnice under the GNU Lesser General
Public License, version 2.1 or later. Each package includes `LGPL-2.1.txt`.
The source archives are [0.1.23 for Linux](https://libnice.freedesktop.org/releases/libnice-0.1.23.tar.gz)
and [0.1.24 for macOS and Windows](https://libnice.freedesktop.org/releases/libnice-0.1.24.tar.gz).

The pseudo-TCP implementation in libnice includes code from libjingle.

```text
libjingle
Copyright 2004--2005, Google Inc.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

 1. Redistributions of source code must retain the above copyright notice,
    this list of conditions and the following disclaimer.
 2. Redistributions in binary form must reproduce the above copyright notice,
    this list of conditions and the following disclaimer in the documentation
    and/or other materials provided with the distribution.
 3. The name of the author may not be used to endorse or promote products
    derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE AUTHOR ``AS IS'' AND ANY EXPRESS OR IMPLIED
WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO
EVENT SHALL THE AUTHOR BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS;
OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR
OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF
ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### libSRTP

The [Ubuntu 22.04 build](https://packages.ubuntu.com/jammy/libsrtp2-1) uses
libSRTP 2.4.2. The GStreamer SDKs for Windows and macOS include
[libSRTP 2.8.0](https://github.com/cisco/libsrtp/tree/v2.8.0).
Both versions carry the following notice.

```text
Copyright (c) 2001-2017 Cisco Systems, Inc.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

  Redistributions of source code must retain the above copyright
  notice, this list of conditions and the following disclaimer.

  Redistributions in binary form must reproduce the above
  copyright notice, this list of conditions and the following
  disclaimer in the documentation and/or other materials provided
  with the distribution.

  Neither the name of the Cisco Systems, Inc. nor the names of its
  contributors may be used to endorse or promote products derived
  from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
COPYRIGHT HOLDERS OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT,
INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT,
STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED
OF THE POSSIBILITY OF SUCH DAMAGE.
```

### usrsctp

GStreamer includes [usrsctp in its SCTP plugin](https://github.com/GStreamer/gstreamer/tree/1.28.10/subprojects/gst-plugins-bad/ext/sctp/usrsctp).

```text
Copyright (c) 2015,  Randall Stewart and Michael Tuexen
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice,
  this list of conditions and the following disclaimer in the documentation
  and/or other materials provided with the distribution.

* Neither the name of usrsctp nor the names of its
  contributors may be used to endorse or promote products derived from
  this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

<details>
<summary>Additional notices from the usrsctp source files</summary>

Files with the same redistribution conditions and disclaimer are grouped together.

```text
Copyright (c) 2001-2008, by Cisco Systems, Inc. All rights reserved.
Copyright (c) 2008-2012, by Randall Stewart. All rights reserved.
Copyright (c) 2008-2012, by Michael Tuexen. All rights reserved.
Copyright (c) 2001-2007, by Cisco Systems, Inc. All rights reserved.
Copyright (c) 2008-2012, by Brad Penoff. All rights reserved.
Copyright (c) 2006-2007, by Cisco Systems, Inc. All rights reserved.
Copyright (c) 2008-2011, by Randall Stewart. All rights reserved.
Copyright (c) 2008-2011, by Michael Tuexen. All rights reserved.
Copyright (c) 2008-2011, by Brad Penoff. All rights reserved.
Copyright (c) 2008-2013, by Michael Tuexen. All rights reserved.
Copyright (c) 2013,      by Lally Singh. All rights reserved.
Copyright (c) 2007, by Cisco Systems, Inc. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

a) Redistributions of source code must retain the above copyright notice,
   this list of conditions and the following disclaimer.

b) Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in
   the documentation and/or other materials provided with the distribution.

c) Neither the name of Cisco Systems, Inc. nor the names of its
   contributors may be used to endorse or promote products derived
   from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO,
THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF
THE POSSIBILITY OF SUCH DAMAGE.
```

```text
Copyright (c) 2001-2007, by Cisco Systems, Inc. All rights reserved.
Copyright (c) 2008-2012, by Randall Stewart. All rights reserved.
Copyright (c) 2008-2012, by Michael Tuexen. All rights reserved.
Copyright (C) 1995, 1996, 1997, and 1998 WIDE Project.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
1. Redistributions of source code must retain the above copyright
   notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the distribution.
3. Neither the name of the project nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE PROJECT AND CONTRIBUTORS ``AS IS'' AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED.  IN NO EVENT SHALL THE PROJECT OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS
OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
SUCH DAMAGE.
```

```text
Copyright (c) 2010-2012, by Michael Tuexen. All rights reserved.
Copyright (c) 2010-2012, by Randall Stewart. All rights reserved.
Copyright (c) 2010-2012, by Robin Seggelmann. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

a) Redistributions of source code must retain the above copyright notice,
   this list of conditions and the following disclaimer.

b) Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in
   the documentation and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO,
THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF
THE POSSIBILITY OF SUCH DAMAGE.
```

```text
Copyright (c) 2011-2012 Irene Ruengeler
Copyright (c) 2011-2012 Michael Tuexen
Copyright (c) 2009-2010 Brad Penoff
Copyright (c) 2009-2010 Humaira Kamal
Copyright (c) 2012 Michael Tuexen
Copyright (c) 2012 Irene Ruengeler
Copyright (c) 1982, 1986, 1988, 1990, 1993
The Regents of the University of California.
Copyright (c) 2004 The FreeBSD Foundation
Copyright (c) 2004-2008 Robert N. M. Watson
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
1. Redistributions of source code must retain the above copyright
   notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE AUTHOR AND CONTRIBUTORS ``AS IS'' AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED.  IN NO EVENT SHALL THE AUTHOR OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS
OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
SUCH DAMAGE.
```

```text
Copyright (c) 1982, 1986, 1990, 1993
The Regents of the University of California.  All rights reserved.
Copyright (c) 1982, 1986, 1993
The Regents of the University of California.  All rights reserved.
Copyright (c) 1987, 1993
The Regents of the University of California.
Copyright (c) 2005 Robert N. M. Watson
All rights reserved.
Copyright (c) 1991, 1993
The Regents of the University of California.  All rights reserved.
Copyright (c) 1980, 1986, 1993
The Regents of the University of California.  All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
1. Redistributions of source code must retain the above copyright
   notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the distribution.
4. Neither the name of the University nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE REGENTS AND CONTRIBUTORS ``AS IS'' AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED.  IN NO EVENT SHALL THE REGENTS OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS
OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
SUCH DAMAGE.
```

```text
Copyright (c) 1982, 1986, 1988, 1993
The Regents of the University of California.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
1. Redistributions of source code must retain the above copyright
   notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the distribution.
3. Neither the name of the University nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE REGENTS AND CONTRIBUTORS ``AS IS'' AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED.  IN NO EVENT SHALL THE REGENTS OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS
OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
SUCH DAMAGE.
```

```text
Copyright (c) 2004-2006 Intel Corporation - All Rights Reserved
This software program is licensed subject to the BSD License,
available at http://www.opensource.org/licenses/bsd-license.html.
```

</details>

## Search engine icons

The icons in [`assets/engines/`](assets/engines/) belong to DuckDuckGo, Google,
Microsoft (Bing) and Startpage, and are their trademarks. Heion shows them only
to say which engine a search goes to. None of these companies is affiliated
with Heion or endorses it. DuckDuckGo's, Google's and Startpage's come from
their own sites and Bing's from
[Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Bing_Fluent_Logo.svg).
They were resized, and the white square behind Startpage's was removed.

## Ideas and methods

- The icon morphing in `heion-core/src/morph.rs` follows the method published
  by morphicons; no code is copied. See
  [`assets/licenses/MORPHICONS-LICENSE`](assets/licenses/MORPHICONS-LICENSE).
- The sidebar and tab workflow take inspiration from
  [Zen Browser](https://zen-browser.app) and Arc.

If you think something is missing or wrongly credited here, please
[open an issue](https://github.com/Goddv/Heion/issues).
