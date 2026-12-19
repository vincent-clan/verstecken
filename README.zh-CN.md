<div align="center">

# Verstecken

**把文件，藏进光里。**

把任意文件织入 *Lumen Bloom* 程序化珠光画作的隐写工具：Rust 编写，同一套 egui 界面同时提供桌面客户端与网页版。

[在线使用](https://vincent-clan.github.io/verstecken/) · [English](README.md) · [命令行](#命令行) · [格式与安全](#格式与安全)

[![CI](https://github.com/vincent-clan/verstecken/actions/workflows/ci.yml/badge.svg)](https://github.com/vincent-clan/verstecken/actions/workflows/ci.yml)
[![Desktop](https://github.com/vincent-clan/verstecken/actions/workflows/desktop.yml/badge.svg)](https://github.com/vincent-clan/verstecken/actions/workflows/desktop.yml)
[![Pages](https://github.com/vincent-clan/verstecken/actions/workflows/pages.yml/badge.svg)](https://github.com/vincent-clan/verstecken/actions/workflows/pages.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-7de8d3.svg)](LICENSE)

</div>

![Verstecken Studio 界面：把文件藏进 Lumen Bloom](assets/screenshot-zh.png)

*Verstecken* 在德语里是“隐藏”的意思。它会把任意文件封进一张新绘制的 Lumen Bloom PNG 的低位像素里；
如果设置了密码，还会用现代认证加密保护文件内容与文件名。解码同样在本地完成——没有服务器、没有上传、没有遥测。

这是一次彻底的 **Rust** 重写：同一份纯 Rust 核心同时驱动原生 **egui/eframe** 桌面应用、**WASM** 网页应用与
**CLI**。载体不再借用鸭子卡通，而是每次按所需分辨率现场绘制的原创画作。

## 亮点

- **原创隐写图案 Lumen Bloom。** 六瓣珠光玻璃花围绕一颗珍珠，背景有星尘、光带与轨道细环；提供
  *Nocturne（午夜青）*、*Aurora（极光翡翠）*、*Ember（珊瑚余烬）*、*Tide（冰川贝粉）* 四套配色。
  全部由 Rust 纯程序绘制，原生与网页像素一致。
- **线性时间隐写。** 位打包只扫描数据一遍，不存在逐位查找像素的开销。原生 CLI 封存 1 MiB 文件（含绘制
  960 × 960 画作与写出 PNG）约 **0.2 秒**；1024² 画作的 PNG 编码约 12 毫秒。
- **自适应画布。** 正方形画布从 768 px 起、以 64 px 为步长增长到 3072 px，只画“刚好装下”的尺寸；
  不再需要额外的“把文件塞进像素 PNG”模式。
- **真正的加密。** 密码经 **Argon2id**（19 MiB、t=2、p=1）派生 256 位密钥，再用 **XChaCha20-Poly1305**
  加密文件名与内容；12 字节文件头作为 AAD 参与认证。每次封存都使用新的随机盐与 24 字节 nonce。
- **无密码也有完整性保护。** 不设密码时，使用 **BLAKE3-64** 校验文件头与数据包；图片被误改或拿错时
  会明确报错，而不是解出一堆乱码。
- **客户端与网页共用一套界面。** 同一套 egui 工作室既可作为桌面窗口运行（`verstecken-studio`），
  也可编译为浏览器应用；网页端的选文件、拖放与下载全部在本地完成。
- **中英双语界面。** 内嵌 Fraunces、Manrope 与 Noto Sans SC 子集字体，各平台排版一致。
- **命令行工具。** `verstecken encode | decode | inspect | preview`，方便自动化与基准测试。

## 快速开始

### 网页版

打开 **<https://vincent-clan.github.io/verstecken/>**。绘制、Argon2id、加密与 PNG 编码全部在你的浏览器标签页内
完成，文件不会离开本机。

### 桌面客户端

需要较新的稳定版 Rust 工具链（开发环境为 Rust 1.100 / edition 2024）。

```bash
cargo run --release -p verstecken-app --features native --bin verstecken-studio
```

产物为 `target/release/verstecken-studio`（Windows 下带 `.exe`）。窗口图标同样由 Lumen Bloom 生成器现场绘制。

桌面版归档（Windows x86_64、Linux x86_64、macOS universal `.app`）由
[Desktop build 工作流](https://github.com/vincent-clan/verstecken/actions/workflows/desktop.yml) 构建：
推送到 `release` 分支（或 `v*` 标签）会触发构建并发布到
[GitHub Releases](https://github.com/vincent-clan/verstecken/releases)，附带 `SHA256SUMS.txt`；
`release` 分支会根据 `Cargo.toml` 中的版本生成 `v<版本>` 标签（当前为 `v0.1.0`）。
每次运行也会上传可下载的归档产物，`workflow_dispatch` 仅构建、不发布 Release。
macOS 应用仅做 ad-hoc 签名、未公证，首次打开请右键选择“打开”。

### 命令行

```bash
cargo install --path crates/verstecken-cli --locked
# 命令名：verstecken
```

```text
verstecken encode <INPUT> [-o OUT.png] [--theme nocturne|aurora|ember|tide]
                  [--fidelity gallery|balanced|compact] [--bits 1..=3]
                  [--password <PW>] [--size 768..=3072] [--force]
verstecken decode <CARRIER.png> [-o FILE_OR_DIR] [--password <PW>] [--force]
verstecken inspect <CARRIER.png>
verstecken preview <OUT.png> [--theme ...] [--size 1024] [--force]
```

示例：

```bash
# 把 report.pdf 用密码封进 Tide 配色的画作（默认 2 bit 均衡精度）
export VERSTECKEN_PASSWORD='correct horse battery staple'   # 避免写入命令历史
verstecken encode ./report.pdf -o ./report-art.png --theme tide
verstecken inspect ./report-art.png
verstecken decode ./report-art.png -o ./recovered/            # 还原为 recovered/report.pdf
```

PowerShell：`$env:VERSTECKEN_PASSWORD = "…"`；也可以使用 `--password`。设置 `VERSTECKEN_LANG=zh` 或传入
`--zh` 可让桌面客户端以中文启动。

不设密码时，`encode` 会明确提示：文件只是被隐藏并校验，**并未加密**。

## 使用界面

1. **藏入**：拖入或选择任意文件；选择四套配色之一与嵌入精度（1/2/3 bit）。面板会显示即将绘制的画布尺寸、
   容量占用条与加密状态。可填写可选密码，然后点击 **封入画作**。完成后可在右侧画廊下方保存 PNG；
   内存中的结果与写入 PNG 的像素完全一致。
2. **取出**：选择或拖入一张原始 Verstecken PNG；如封存时设过密码，请输入密码，然后点击 **取出隐藏文件**。
   隐藏的文件名与内容会被还原，可继续保存。密码错误、缺少密码、图片被转码或损坏时都会给出具体提示。

原生客户端支持把文件拖到窗口上（带全屏投放提示）；网页端支持点击选择、拖放以及 Blob 下载。界面宽度小于
1000 px 时自动改为上下堆叠布局。

### 载体画作：Lumen Bloom

| 配色 | 气质 |
| --- | --- |
| **Nocturne** | 午夜青与兰紫交织 |
| **Aurora** | 极地翡翠渐入浅金 |
| **Ember** | 深梅暮色上的珊瑚余温 |
| **Tide** | 冰川蓝映着贝壳粉余晖 |

<p align="center">
  <img src="assets/themes.png" alt="Lumen Bloom 的 Nocturne、Aurora、Ember、Tide 四套配色" width="840">
</p>

画作是确定性的、完全不透明的 RGB 图像，并与分辨率无关：768 px 预览与 3072 px 载体拥有相同构图，抗锯齿、
细颗粒与星尘随像素网格缩放。连续渐变与细颗粒为低位修改提供了良好掩护；默认的 2-bit 在视觉上无损，
3-bit 则以略微柔化的微纹理换取 1.5 倍容量。

## 精度与容量

| 档位 | 每通道位数 | 3072² 最大载荷 | 说明 |
| --- | --- | --- | --- |
| 画廊 Gallery | 1 | ≈ 3.3 MiB | 画质最忠实，容量最小 |
| **均衡 Balanced（默认）** | 2 | ≈ 6.7 MiB | 在本画作上肉眼难辨差异 |
| 紧凑 Compact | 3 | ≈ 10.1 MiB | 容量最大，微纹理略柔 |

最小 768² 画布分别可容纳 216 KiB / 432 KiB / 648 KiB。画布取能装下“文件头 + 数据块”的最小 64 px 倍数。
CLI 的 `--size` 可固定画布，但必须在 768–3072 px 之间且为 64 的倍数。

## 格式与安全

载荷写入每个 RGB 字节的低 `bits` 位（从不使用 alpha），按行优先、R → G → B 的顺序密集排列。位流按
**LSB 优先**跨字节紧密打包，因此映射是一次线性扫描。所有整数均为小端。

```text
载体位流
┌──────────────── 12 字节文件头 ────────────────┐┌──────────── 数据块（blob_len 字节）────────────┐
│ "VSTK" │ 版本=1 │ bits │ flags │ 主题 │ blob_len (u32) │ 数据块 …                                    │
└───────────────────────────────────────────────┘└──────────────────────────────────────────────┘

flags bit 0 = 已加密；主题 0 Nocturne / 1 Aurora / 2 Ember / 3 Tide

数据包 Bundle（数据块的明文）：
  name_len (u16) │ 文件名（UTF-8，≤ 255 字节）│ 文件内容 …

明文数据块：
  bundle │ BLAKE3-64( "verstecken-v1-checksum\0" │ 文件头 │ bundle )

加密数据块：
  salt (16) │ XChaCha20 nonce (24) │ AEAD 密文(bundle, AAD = 文件头, tag 16)
```

- **密钥派生**：Argon2id v0x13，内存 19 MiB，迭代 2 次，并行度 1，输出 32 字节密钥。
- **认证加密**：XChaCha20-Poly1305；每次封存由操作系统 CSPRNG（`getrandom`）生成新的 16 字节盐与
  24 字节 nonce。文件头作为 AAD 参与认证，因此主题、位数、长度等被篡改都会在解密时被发现。
- **文件名处理**：只保存文件名本身（basename）；去除控制字符，Windows 保留字符替换为 `_`，按 UTF-8
  字节上限 255 截断且不拆开字符。取出时会再次清洗文件名，之后才会交给保存对话框。
- **错误区分**：缺少密码（`PasswordRequired`）、密码错误或密文被改（`DecryptFailed`）、校验失败
  （`Corrupt`）、不是 PNG、不是 Verstecken 载体（`NoPayload`）、文件头畸形等都有独立错误类型，并在界面中翻译。

### 需要了解的局限

- **仅支持 PNG，且怕任何二次编辑。** 这是空间域 LSB 隐写，不是水印。把载体另存为 JPEG/WebP、缩放、裁剪、
  色彩管理或加滤镜都会破坏或打乱载荷。请原样保留 Verstecken 写出的 PNG；完整性校验只能发现损坏，不能修复。
- **隐写不等于不可检测。** LSB 修改的是真实像素的低位；拥有原始封面或强统计手段的分析者可能发现“图里藏了数据”。
  加密保护的是“藏了什么”；密码错误时，除文件头字段（版本、位数、主题、数据块长度）外不会泄露明文信息。
- **密码强度仍然重要。** Argon2id 只是提高暴力破解成本，弱密码依旧弱；没有密钥托管或找回机制。
- **不设密码就不保密。** 明文模式只做隐藏与校验，任何了解格式的人都能提取文件；界面与 CLI 都会明确提示。
- **大小上限。** 超过 3072² Compact 容量的文件会被明确拒绝，请拆分文件或等待未来格式版本提高上限。

## 命令行参考

`verstecken encode`

| 参数 | 含义 |
| --- | --- |
| `-o, --output <PATH>` | 输出 PNG（默认在当前目录生成 `<原名>-verstecken.png`） |
| `--password <PW>` | 用密码加密；也会自动读取 `VERSTECKEN_PASSWORD` 环境变量 |
| `--theme <THEME>` | `nocturne`（默认）、`aurora`、`ember`、`tide` |
| `--fidelity <PRESET>` | `gallery`、`balanced`（默认）、`compact` |
| `--bits <1..=3>` | 显式指定每通道位数（与 `--fidelity` 冲突） |
| `--size <PX>` | 固定画布边长，768–3072 且为 64 的倍数（默认自动） |
| `--force` | 覆盖已有输出文件 |

`verstecken decode` 支持 `-o <文件或目录>`（已存在的目录、以路径分隔符结尾，或不存在且无扩展名的名称都视为目录）、
`--password` / `VERSTECKEN_PASSWORD` 与 `--force`。`verstecken inspect` 无需密码即可查看文件头信息；
`verstecken preview` 只绘制不含载荷的封面。

## 构建网页版

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # 与 Cargo.lock 一致
trunk serve --open            # http://127.0.0.1:8080
trunk build --release         # 静态站点输出到 dist/（相对路径，可直接部署 Pages）
```

`index.html` 通过 Trunk 加载 cdylib 形式的 `verstecken-app`。与浏览器交互的 wasm-bindgen 桥位于
`crates/verstecken-app/src/platform.rs`（文件选择、Blob 下载、拖放、语言检测）；`src/lib.rs` 中的
`#[wasm_bindgen(start)] web_start` 负责启动 eframe `WebRunner`。如果更新依赖后 Cargo 升级了
`wasm-bindgen`，请安装匹配版本的 `wasm-bindgen-cli`（Trunk 通常会自动下载）。

## 仓库结构

```text
crates/
  verstecken-core/   格式、密码学（Argon2id + XChaCha20-Poly1305 + BLAKE3）、位流、PNG 读写、
                     Lumen Bloom 渲染器、往返与篡改测试
  verstecken-cli/    `verstecken` 命令行工具
  verstecken-app/    共用的 egui/eframe 工作室、原生入口（`verstecken-studio`）、
                     网页平台桥与 wasm 启动入口
assets/fonts/        OFL 许可的内嵌字体（Fraunces、Manrope、Noto Sans SC 子集）
index.html           Trunk 入口与带加载动画的页面
Trunk.toml           Trunk 构建配置（相对 public URL）
.github/workflows/   CI、桌面版构建/发布与 GitHub Pages 部署
```

## 开发与测试

```bash
# 核心 + CLI 单元/集成测试（格式、密码学、篡改检测、PNG、位打包）
cargo test -p verstecken-core -p verstecken-cli

# 客户端测试
cargo test -p verstecken-app --features native

# WASM 编译检查
rustup target add wasm32-unknown-unknown
cargo check -p verstecken-app --lib --target wasm32-unknown-unknown

# 生成静态网页
trunk build --release
```

渲染基准（release）：

```bash
cargo run --release -p verstecken-core --example preview -- nocturne 1024 /tmp/cover.png
```

原生渲染会按行带并行使用可用 CPU 核心，并用多项式近似快速计算 `sin`、`exp2`、`atan2`，以保证 WASM 端仍然流畅。
PNG 输出为无损 RGB8；画廊只为 GPU 纹理上传对超大成品画布做预览降采样。

## 字体与许可

- 代码与生成的画作：**MIT**，见 [LICENSE](LICENSE)。
- 内嵌字体采用 **SIL Open Font License 1.1**：Fraunces、Manrope 与 Noto Sans SC（按界面所需的拉丁/中文范围取子集）。
  许可文本与来源见 [`assets/fonts/`](assets/fonts/README.md)。

## 负责任地使用

Verstecken 为个人隐私而做：把敏感文件藏进一张你自己掌控的图片，或通过无损图片传递文件而不依赖云服务。
请勿用它违反当地法律法规、侵犯他人版权或其他权利，或伤害他人。使用方式由你自行负责。
