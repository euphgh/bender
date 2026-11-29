# 2. 技术规范：Content Revision Protocol v1

> 本章是协议核心。实现必须逐字节一致，否则同一 Package 在不同版本 Bender 中会得到不同 Revision。
> 本章的规则一经正式冻结或作为稳定协议投入工程使用，语义修改必须升级协议版本。当前 Q1 修订发生在未发布的内部开发阶段，继续使用 `sha256-v1:`；旧 P1 的 Filelist 收集语义被替代，相关 Revision 必须重新计算。

## 2.1 计算模型

对任意 Package \(P\)：

```text
R(P) = SHA256( Encode(F_P) )
F_P  = F_M ∪ F_S ∪ F_I ∪ F_L ∪ F_E  // 去重后的受管理文件集合
```

| 集合 | 定义 |
| :--- | :--- |
| \(F_M\) | Package 自身的 `Bender.yml` |
| \(F_S\) | Package 自身直接声明及 Bender 解析 Filelist 得到的所有自有源文件 |
| \(F_I\) | Package 自身管理的 Include Files（含 Filelist 解析出的 Include Directory） |
| \(F_L\) | Package 自身的 `Bender.lock`（如果存在） |
| \(F_E\) | `external_flists` 声明及现有 Parser 支持的解析过程实际消费的 Filelist 文件本身 |
| \(F_P\) | 完整且去重后的 Hash 输入文件集合 |

无论是否存在 `Bender.lock`，都使用同一模型；不得根据 Lockfile 是否存在切换 Revision 类型。

实现必须复用 Bender 现有的 Manifest / Source Group 解析结果，不得另写 YAML 或源文件解析器。
对应源码：`src/config.rs` 的 `Manifest`、`Sources`、`SourceFile`。

## 2.2 Manifest

`Bender.yml` 必须参与计算，使用 Bender 实际识别到的 Manifest 文件的**原始字节**。

以下修改都会改变 Revision：Package 名称、依赖声明、源文件列表与顺序、Target 表达式、Define、
Include Directory、注释、空格、换行。v1 不做 YAML 语义归一化，原因与 Git Commit 区分原始字节一致。

## 2.3 Source Files

收集 Package 自身在 Manifest 中声明的全部源文件：

1. 递归遍历所有嵌套 Source Group（`SourceFile::Group`）；
2. 收集所有 Target 条件下声明的源文件；
3. 不按命令行 Target 过滤；
4. 不按文件扩展名过滤；
5. 不收集其他 Dependency Package 的 Source Group；
6. 不应用跨 Package 的 `override_files` 规则缩减集合；
7. 同一规范化路径只保留一次。

示例：

```yaml
package:
  name: router

sources:
  - rtl/router.sv
  - rtl/arbiter.sv
  - target: simulation
    files: [tb/router_tb.sv]
  - target: synthesis
    files: [rtl/router_synth.sv]
```

无论执行 `-t synthesis` 还是 `-t simulation`，输入都必须包含 `Bender.yml`、两个 RTL 文件、
`tb/router_tb.sv` 和 `rtl/router_synth.sv`。

**Content Revision 标识 Package，而不是某一次 Target 下的构建。**

### 2.3.1 External Filelists（Q1）

**【规范】** Content Revision 标识 Bender 管理的 Package 内容，而不是 Git 跟踪的文件树。External Filelist 是一种已有源文件声明机制；直接声明、glob 和 Filelist 引用的自有文件应具有一致的内容覆盖。Manifest/Filelist 原始字节仍参与 Hash，不要求不同声明方式产生相同 Revision。

- `external_flists` 声明的 Filelist 文件本身按原始字节纳入 Hash；保留现有 Bender 对 Filelist 路径的解释。
- 必须复用 Bender 现有 Filelist Parser，收集其识别的 Source Files；解析出的 Include Directories 按 §2.4 的相同规则收集。Define、编译顺序及其他 Filelist 文本通过原始字节覆盖。
- 递归遍历所有 Source Group，处理所有 Target 下的 Filelist，不依据当前 Target 筛选。
- 嵌套 Filelist 仅在现有 Parser 支持时按其语义展开；解析实际消费的每个 Filelist 本身均纳入 Hash。不得新增独立 EDA 方言 Parser。
- Filelist 本身、解析出的 Source File 和显式 Include Directory 均须遵守 §2.5、§2.7–2.9 的所有权、内部目录、路径规范化、文件类型和 symlink 限制；解析后的源文件按显式声明处理，Include Directory 内的扫描按隐式收集处理。跨 Package 或越界引用必须报错。
- 缺失、不可读的 Filelist、已识别 Source 或显式 Include Directory，以及现有 Parser 返回的解析错误，必须使计算失败；不得静默忽略已识别输入或退回仅 Hash Filelist。
- 与普通 Source、Include 或其他 Filelist 重复引用的规范化路径只进入集合一次。
- Parser 未支持的语法遵循现有 Bender 语义，不自行扩展。若现有 Parser 忽略未知路径型语法，必须明确记录覆盖限制，不宣称完整 EDA 输入校验；是否增加严格诊断可另行评估。
- 复用解析能力不等于调用完整构建流程；Engine 仍须独立于 Resolver、Checkout、网络和父 Package 配置，不执行生成器或修改文件。普通 sources/script 行为不因本功能改变。

**示例**：`sources.f` 声明 `rtl/router.sv` 和 `+incdir+include`，则 Filelist 原始字节、Router RTL 及按 §2.4 收集的 include 内容均参与 Hash。即使 RTL 只通过 Filelist 声明，修改它也应改变 Revision。

本规则替代 P1 初版的“仅 Hash .f 原始字节、不展开”方案。由于尚未正式冻结，本次仍采用 `sha256-v1:`，Canonical Encoding 不变；旧开发版相关 Revision 不具备兼容保证，须重新计算。

## 2.4 Include Files

`include_dirs`（Source Group 内）与 `export_include_dirs`（Package 级）都支持 Target 条件，
必须纳入计算。Filelist Parser 识别的 Include Directory 也按本节处理。v1 采用保守的目录扫描，不解析 `` `include `` 语句。

| ID | 要求 |
| :--- | :--- |
| INC-01 | 收集 Package 自身声明的所有 Include Directory |
| INC-02 | 包含所有 Target 条件下声明的 Include Directory |
| INC-03 | 递归收集目录中的所有普通文件 |
| INC-04 | 不按 `.svh`、`.vh` 等扩展名过滤 |
| INC-05 | 不收集依赖继承而来的 Include Directory |
| INC-06 | 与 Source Files 重复时去重 |
| INC-07 | 不将空目录本身纳入 Hash |

示例：

```yaml
export_include_dirs: [include]

sources:
  - include_dirs: [rtl/include]
    files: [rtl/router.sv]
```

`include/defs.svh`、`include/macros.svh`、`include/internal/config.vh`、`rtl/include/router_defs.svh`
都参与 Content Revision。

**取舍**：Include Directory 中的无关文件也会改变 Revision。维护者不应把构建目录、临时目录、
或包含其他 Package 的整个目录声明为 Include Directory。v1 不做 HDL 预处理依赖分析。

## 2.5 Package 所有权与嵌套 Package

### 2.5.1 边界

Content Revision Engine 以**当前 Package Root** 为文件收集边界。所有显式声明的受管理文件必须位于
该边界内，并遵循 2.7 的路径规则。该判断只依赖本地文件系统和 Bender Manifest，**不依赖网络或 Resolver**。

### 2.5.2 显式与隐式收集

| 类型 | 说明 |
| :--- | :--- |
| Explicit Source | Manifest 直接声明或经现有 Filelist Parser 识别的源文件，以及 Filelist 本身 |
| Implicit Include File | 直接声明或 Filelist 解析出的 Include Directory 递归扫描得到的文件 |

两类来源分别处理，最终合并去重。

### 2.5.3 嵌套 Package

Include Directory 递归扫描时：

- 若子目录包含独立的 `Bender.yml`，将其视为嵌套 Package 边界；
- **默认停止向该子目录内部递归**；
- 不隐式收集子 Package 的源文件、Manifest 和 Lockfile。

示例：

```text
soc/
├── Bender.yml
├── Bender.lock
├── rtl/
└── ip/router/
    ├── Bender.yml
    ├── Bender.lock
    └── rtl/
```

即使 SoC 声明了范围过大的 Include Directory，也不能把 Router 整个 Package 并入 SoC 的 Revision。

### 2.5.4 显式跨 Package 引用

如果当前 Package **显式声明**另一个嵌套 Package 拥有的源文件，v1 必须返回错误。
推荐通过 Bender Dependency 引用该 Package，而不是跨内容边界直接引用文件。

如果声明的 Include Directory 本身是嵌套 Package Root，或位于嵌套 Package 内
（其自身或祖先目录含 `Bender.yml`，且不是当前 Package Root），也应按跨 Package 引用处理，返回错误。这是 v1 的严格约束，可能不兼容部分 Monorepo 组织方式。

### 2.5.5 Include Directory 等于 Package Root

允许 Include Directory 指向 Package Root，但必须应用：

- 内部管理目录排除规则（2.7）；
- 嵌套 Package 边界规则；
- 文件类型检查（2.9）；
- 确定性路径排序与去重。

此时大量普通文件参与 Hash 属于保守策略的预期行为。

### 2.5.6 生成文件

Chisel、SpinalHDL 等生成器产生的 RTL：

- 已生成且被 Bender 管理的文件必须参与 Hash；
- 不要求生成器自身的 Git 仓库存在；
- Engine 不负责执行生成器；
- 声明的生成文件尚不存在时，Revision 计算必须失败。

正确工作流：

```text
Generate RTL -> Bender Update / Revision -> Dependency Verification -> Build
```

## 2.6 Bender.lock 作为输入

Package Root 下存在 `Bender.lock` 时，必须作为普通受管理文件参与 Hash：

- 只读取当前 Package 自身的 Lockfile；
- 使用原始文件字节；
- 不修改格式、不重新解析依赖、不检查内部 Revision 是否有效；
- 不自动生成缺失的 Lockfile；
- 不读取父 Package 的 Lockfile。

不存在 Lockfile 时该文件不进入集合，不是错误。缺失与存在但为空（0 字节）必须产生不同 Revision。

## 2.7 排除项

| 内容 | 处理方式 |
| :--- | :--- |
| `.git/` | 不参与 |
| `.bender/` | 不参与 |
| `Bender.local` | 不作为独立输入 |
| `workspace.checkout_dir` | 不参与（内部目录） |
| `workspace.package_links` 目标 | 不参与（内部链接） |
| 嵌套 Package 目录 | 不隐式参与 |
| README、LICENSE、文档 | 除非被明确声明 |
| 构建产物 | 除非被明确声明 |
| 未声明的 RTL | 不参与 |
| 依赖 Package 的源文件 | 不参与 |
| 父 Package 的 Manifest / Lockfile | 不参与 |
| 文件时间戳、所有者、组、普通权限 | 不参与 |
| Package Root 绝对路径 | 不参与 |

隐式扫描先排除上述内部管理路径，再检查剩余路径的文件类型，因此内部 package_links
不会触发 symlink 错误。显式将内部管理路径列为 source/include 则报错，不静默省略。

`Bender.local` 的作用体现在有效依赖解析结果中：若依赖被本地 Override 替换，
按实际使用的 Effective Source 执行对应的 Revision 管理（见 [03-lockfile](./03-lockfile.md)）。

## 2.8 路径规范化与边界

所有 Hash 输入必须表示为 Package Root 下的规范化相对路径：

```text
rtl/router.sv
include/defs.svh
tb/router_tb.sv
```

不允许最终结果指向 `../external/router.sv`、`../../common/defs.svh`、`/absolute/path/router.sv`。

规范化规则：

- 消除多余的 `.`；
- 消除可安全解析的 `..`；
- 序列化统一使用 `/`；
- 不做大小写转换；
- 不做 Unicode 归一化；
- 拒绝 Manifest 或 Filelist 中显式声明的绝对受管理路径，包括环境变量展开后的绝对路径；
- Bender 解析器内部生成的绝对路径仅用于读取，编码前转为包内相对路径；
- 检测并拒绝逃逸 Package Root 的路径；
- 检测嵌套 Package 或其他 Package 拥有的文件。

```text
rtl/./router.sv        → rtl/router.sv
rtl/fifo/../router.sv  → rtl/router.sv
```

规范化后相同路径只进入集合一次。现有工程使用绝对路径或 `../` 引用外部源文件时，v1 必须明确报错，
不得静默遗漏。这是 Content Revision v1 的新增约束。

## 2.9 符号链接与特殊文件

| 文件类型 | 行为 |
| :--- | :--- |
| 普通文件 | 支持 |
| 普通目录 | 用于 Include Directory 遍历 |
| Symbolic Link | 拒绝 |
| FIFO / Socket / Block Device / Character Device | 拒绝 |

受管理文件本身或其相对路径组件包含符号链接时，返回明确错误。
Package Root 自身可经过规范化定位，但内部受管理文件不得通过符号链接逃逸。

检测方式：从 Package Root 到目标文件的每一级组件都使用 `symlink_metadata()` 检查；
`walkdir` 使用 `follow_links(false)`，遇到 symlink 直接报错。

后续版本若支持符号链接，必须独立定义 Hash 语义，不得静默修改 v1。

## 2.10 文件顺序

所有文件按规范化相对路径的 **UTF-8 字节序升序**排列：

```text
Bender.lock
Bender.yml
include/defs.svh
rtl/arbiter.sv
rtl/fifo.sv
rtl/router.sv
```

不得依赖文件系统遍历顺序、HashMap 迭代顺序、Locale、Source Group 遍历顺序、并行计算完成顺序。
由于 `Bender.yml` 参与 Hash，源文件声明顺序的信息不会因路径排序丢失。

Rust 中 `str::as_bytes().cmp()` 即字节序；编码前仍建议显式排序一次。

## 2.11 Canonical Binary Encoding v1

所有整数为无符号、Big-endian。

### Header

| 字段 | 类型 | 内容 |
| :--- | :--- | :--- |
| Domain | Bytes | `bender-content-revision` |
| Terminator | u8 | `0x00` |
| Format Version | u32 BE | `1` |
| File Count | u64 BE | 去重后的文件数量 |

Domain 与 Format Version 用于防止不同 Hash 协议之间的语义混淆。

### File Record（按路径排序后依次写入）

| 字段 | 类型 | 内容 |
| :--- | :--- | :--- |
| Path Length | u64 BE | 相对路径 UTF-8 字节长度 |
| Path | Bytes | 规范化相对路径 |
| File Digest | Bytes[32] | 文件原始内容的 SHA-256（二进制，不是 hex） |

```text
ContentRevision = SHA256(
    DOMAIN_BYTES
    || BE_U32(1)
    || BE_U64(FileCount)
    || FileRecord[0]
    || ...
    || FileRecord[N-1]
)

FileRecord = BE_U64(PathByteLength) || PathBytes || SHA256(FileBytes)
```

采用长度前缀而不是换行/特殊字符分隔，避免文件名含空格、换行时产生歧义。

**【规范澄清】Domain 的 NUL 只出现一次。**
写入 ASCII `bender-content-revision`，紧接着写入单个 `0x00`，再写 Format Version。
即 `const DOMAIN: &[u8] = b"bender-content-revision\0";` 然后只 `update(DOMAIN)`，
不得再额外写一次 NUL。Golden Test Vector 必须覆盖这一字节序列。

编码细节：

1. File Count 为去重后的数量；`Bender.yml` 必然存在，正常 `N >= 1`。
2. Path 为 `/` 分隔的相对路径，必须是合法 UTF-8。
3. File Digest 使用 32 字节二进制，hex 只用于展示。
4. 空文件也参与，Digest 为 `SHA256("")`。
5. 缺失 Lockfile 时该文件不出现，而不是空记录。
6. 文件以二进制读取，不做换行/BOM/编码转换、不做格式化，也不对 RTL 预处理。
7. 不允许截断 Hash 用于完整性校验。

## 2.12 Revision 格式与协议版本

### 2.12.1 字符串格式

Content Revision v1 的正式格式：

```text
sha256-v1:<64 lowercase hexadecimal characters>
```

示例（仅格式演示）：

```text
sha256-v1:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
```

- `sha256`：Hash 算法；
- `v1`：完整的 Content Revision Protocol Version；
- Digest：按该协议生成的 256-bit Hash。

解析必须严格：只接受 `sha256-v1:` + 恰好 64 个小写十六进制字符。

### 2.12.2 协议版本覆盖范围

`v1` 同时覆盖以下六类规则，正式冻结后任何一类语义变化都必须升级协议版本：

1. 文件集合收集规则；
2. Package 所有权规则；
3. 路径规范化规则；
4. 文件类型规则；
5. 文件内容 Hash 算法；
6. Canonical Encoding。

正式冻结后不允许文件收集规则变化仍标记为同一协议版本。Q1 是冻结前的内部修订例外，不为旧 P1 草案语义提供兼容保证；不得将此例外延伸至正式发布后的协议变更。
外部字符串的 `v1` 与内部编码的 Format Version `1` 必须保持一致。

### 2.12.3 旧 `sha256:` 格式

功能尚未正式发布，内部版本直接使用 `sha256-v1:`，**不要求兼容旧草案的 `sha256:` 格式**；
读取到 `sha256:` 时按 `UnsupportedRevisionFormat` 处理。

如果内部已经存在使用 `sha256:` 的旧 Lockfile：

- 明确旧格式对应的文件收集与编码协议；
- 提供兼容读取或显式迁移机制；
- 不得只修改字符串前缀就假定 Digest 仍然有效。

### 2.12.4 稳定性

v1 正式发布后不得修改：Hash 算法、Domain 字符串、整数字节序、文件排序、路径编码、
Digest 编码、文件集合收集语义。必须修改时定义新协议版本，并提供 Lockfile 迁移与旧版本校验机制。

## 2.13 边界情况速查

| 情况 | 结果 |
| :--- | :--- |
| 缺失 `Bender.lock` | 不进入集合；与空文件不同 |
| 空 `Bender.lock`（0 字节） | 进入集合，Digest = `SHA256("")` |
| 空 Package（只有 `Bender.yml`） | 1 条 File Record |
| 同一文件被多组声明 | 去重后只 Hash 一次 |
| 仅经 Filelist 声明的自有 RTL 或 Include File 变化 | Revision 变化 |
| Filelist 引用已识别但缺失或越界的源文件 | 报错 |
| Filelist 原始字节变化、解析集合不变 | Revision 变化 |
| Include Directory 为空 | 不产生记录 |
| Include Directory 覆盖嵌套 Package | 不收集子 Package |
| 显式引用嵌套 Package 文件 | 报错 |
| 声明的生成文件不存在 | 报错 |
| 文件为二进制 | 正常按字节 Hash |
| LF → CRLF | Revision 变化 |
| 路径非 UTF-8 | 明确报错 |
| 文件不可读 | 明确报错，不得跳过 |
| Hash 期间文件被修改 | 检测并报错（见 [05-implementation](./05-implementation.md)） |
