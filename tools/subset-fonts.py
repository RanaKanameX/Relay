#!/usr/bin/env python3
"""重新生成中文子集字体。

用途：界面新增了 GB2312 以外的汉字时，重新生成 ui/assets/fonts/ 下的
noto-sans-sc.woff2 与 noto-serif-sc-400.woff2。

依赖：
    pip install fonttools brotli

需要联网（仅此脚本，程序运行时不联网）。默认从 jsDelivr 取 Google Fonts 仓库里的
可变字体；网络受限时可用环境变量指定本地文件：

    SANS_SRC=/path/NotoSansSC-VF.ttf SERIF_SRC=/path/NotoSerifSC-VF.ttf \
        python3 tools/subset-fonts.py

字符集 = GB2312 全集（6763 汉字）+ ui/ 与 src/ 中出现的全部字符 + 常用标点与 ASCII。
"""

import os
import pathlib
import subprocess
import sys
import tempfile
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "ui" / "assets" / "fonts"
SCAN_DIRS = [ROOT / "ui", ROOT / "src"]
SCAN_EXT = {".html", ".js", ".css", ".rs", ".md", ".txt"}

SANS_URL = ("https://cdn.jsdelivr.net/gh/google/fonts@main/ofl/notosanssc/"
            "NotoSansSC%5Bwght%5D.ttf")
SERIF_URL = ("https://cdn.jsdelivr.net/gh/google/fonts@main/ofl/notoserifsc/"
             "NotoSerifSC%5Bwght%5D.ttf")

PUNCT = "，。、；：？！“”‘’（）《》〈〉「」『』【】〔〕—…·　～％＃＆＊＋－×÷＝＜＞"
ASCII = "".join(chr(c) for c in range(0x20, 0x7F))


def collect_chars():
    chars = set()
    for base in SCAN_DIRS:
        for path in base.rglob("*"):
            if path.is_file() and path.suffix in SCAN_EXT:
                chars |= set(path.read_text(encoding="utf-8", errors="ignore"))
    chars |= set(PUNCT) | set(ASCII)

    gb = set()
    for hi in range(0xB0, 0xF8):
        for lo in range(0xA1, 0xFF):
            try:
                gb.add(bytes([hi, lo]).decode("gb2312"))
            except UnicodeDecodeError:
                pass
    chars |= gb
    return "".join(sorted(chars))


def fetch(url, env_key, dest):
    local = os.environ.get(env_key)
    if local:
        dest.write_bytes(pathlib.Path(local).read_bytes())
        return
    print(f"下载 {url}")
    with urllib.request.urlopen(url, timeout=180) as resp:
        dest.write_bytes(resp.read())


def main():
    try:
        from fontTools.ttLib import TTFont  # noqa: F401
    except ImportError:
        sys.exit("缺少 fonttools：pip install fonttools brotli")

    text = collect_chars()
    OUT.mkdir(parents=True, exist_ok=True)
    chars_file = OUT.parent / ".subset-chars.txt"
    chars_file.write_text(text, encoding="utf-8")
    print(f"字符集 {len(text)} 个码位")

    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        sans = tmp / "sans.ttf"
        serif = tmp / "serif.ttf"
        fetch(SANS_URL, "SANS_SRC", sans)
        fetch(SERIF_URL, "SERIF_SRC", serif)

        base = ["pyftsubset", f"--text-file={chars_file}",
                "--layout-features=kern,liga,clig,calt,ccmp,locl,mark,mkmk",
                "--flavor=woff2", "--no-hinting"]

        # 无衬线保留可变字重轴，一个字重一个文件覆盖 400/500/600。
        subprocess.run(base + [f"--output-file={OUT / 'noto-sans-sc.woff2'}", str(sans)],
                       check=True)

        # 衬线只用于正文，固定 400 一档，体积更小。
        from fontTools.ttLib import TTFont
        from fontTools.varLib.instancer import instantiateVariableFont

        font = TTFont(str(serif))
        instantiateVariableFont(font, {"wght": 400}, updateFontNames=True)
        serif400 = tmp / "serif-400.ttf"
        font.save(str(serif400))
        subprocess.run(base + [f"--output-file={OUT / 'noto-serif-sc-400.woff2'}",
                               str(serif400)], check=True)

    chars_file.unlink()

    for name in ("noto-sans-sc.woff2", "noto-serif-sc-400.woff2"):
        size = (OUT / name).stat().st_size / 1024
        print(f"{name:26} {size:7.0f} KB")


if __name__ == "__main__":
    main()
