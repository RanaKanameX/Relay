# 内置字体与图形资源

界面所用的字体与图标均为开源许可，可免费商用，随程序一同分发，运行时不访问网络。

## 字体

| 文件 | 字体 | 字重 | 许可 | 版权 |
|---|---|---|---|---|
| `space-grotesk-latin-*.woff2` | Space Grotesk | 400 / 500 / 600 / 700 | OFL-1.1 | Copyright 2018 The Space Grotesk Project Authors (https://github.com/floriankarsten/space-grotesk) |
| `lora-latin-*.woff2` | Lora | 400 / 600 | OFL-1.1 | Copyright 2011 The Lora Project Authors (https://github.com/cyrealtype/Lora-Cyrillic) |
| `jetbrains-mono-latin-400-normal.woff2` | JetBrains Mono | 400 | OFL-1.1 | Copyright 2020 The JetBrains Mono Project Authors (https://github.com/JetBrains/JetBrainsMono) |
| `noto-sans-sc.woff2` | Noto Sans SC | 可变 100–900 | OFL-1.1 | Copyright 2014-2021 Adobe (http://www.adobe.com/), with Reserved Font Name 'Source' |
| `noto-serif-sc-400.woff2` | Noto Serif SC | 400 | OFL-1.1 | Copyright 2014-2021 Adobe (http://www.adobe.com/), with Reserved Font Name 'Source' |

英文字体为上游原始文件，未作修改。

两款中文字体做了子集化：用 `fonttools` 保留 GB2312 全集（6763 汉字）、界面实际用字与
常用标点，共 6871 个码位；未命中码位的字移除以控制体积。**字形轮廓与字宽未作任何改动。**

按 OFL 1.1 的要求：文件内保留原版权声明与许可信息；上游保留字体名为 `Source`，
本程序未使用该名称，子集文件在 CSS 中以独立家族名引用，不构成对保留名的使用。

OFL 1.1 许可全文见同目录 `OFL.txt`。

## 图标

界面图标取自 [Lucide](https://github.com/lucide.dev) 0.468，许可 ISC，可商用。
图标在 `ui/sprite.svg` 内以内联 `<symbol>` 形式重新组织（仅合并为 sprite，路径数据未改动）。

```
ISC License

Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as part of
Feather (MIT). All other copyright (c) for Lucide are held by Lucide Contributors
2022.

Permission to use, copy, modify, and/or distribute this software for any purpose
with or without fee is hereby granted, provided that the above copyright notice
and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS
OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
THIS SOFTWARE.
```

## 程序图标

`relay.ico`（EXE 图标）与 `tray.rgba`（托盘图标）由本项目自有图形生成，无第三方权利。

## 其他

二维码在运行时由 `qrcode`（MIT / Apache-2.0）生成，不含第三方图片素材。
未使用任何需付费、需署名展示或限制商用的字体、图标库或图片素材。
