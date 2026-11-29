# P1 实现与验证记录

日期：2026-11-27。范围：Standalone Content Revision；P2 Locking、P3 Verification 尚未实现。

**历史验证说明（Q1 修订）**：以下为 2026-11-27 P1 初版实际实现与测试记录，结果不作追溯修改。后续用户已确认展开 Filelist，并继续使用尚未冻结的 `sha256-v1:`；新规范见 [§2.3.1](./02-specification.md#231-external-filelistsq1)。本次仅修改文档，Q1 新规则尚未实现或验证。

## 已实现（初版）

- `src/content_revision/`：复用现有 Manifest 类型、环境变量与 glob 解析，独立收集 Package 自有内容。
- `calculate(root)` 返回 Revision 与输入集合；`calculate_content_revision(root)` 返回 Revision。
- SHA-256、单 NUL Domain、Big-endian 长度编码、UTF-8 字节序、严格 `sha256-v1:` 类型。
- `bender revision` 与 `--files`；`-t/--target` 接受但不筛选文件。
- `.f` 只 Hash 原始字节，按字面文件名处理，不展开；其他 sources/include 声明仍独立生效。
- 嵌套包扫描边界、路径越界/绝对声明/符号链接/特殊文件/不可读文件检查。
- 原始 Lockfile 可缺失、为空或不合法 YAML；不解析其内容。
- 流式 Hash；文件读前读后元数据检查，结束时重新收集检查输入成员变化。
- 普通 sources/script 的 `.f` 展开保持原有行为。

原来的计划文件本身未被 Git 跟踪，本次将计划、用户确认的规则和此验证记录一起纳入版本管理。

## 实际验证结果

环境：Linux x86_64，Rust/Cargo 1.99.1，clang 18，CMake 3.28.3。

| 验证 | 结果 |
| :--- | :--- |
| 首批 18 个 CLI 测试在旧实现上执行 | 0 通过、18 失败，旧 CLI 无 revision 命令 |
| P1 新增测试 | 4 个协议单元测试 + 29 个集成测试通过 |
| `cargo test --workspace` | 85 通过、0 失败；57 个原有 CLI 对比用例和 1 个原有 doctest 按原标记忽略 |
| 无默认功能的 lib + content_revision 测试 | 21 + 29 通过 |
| 默认功能构建 | 通过，含 Slang |
| `cargo build --no-default-features` | 通过 |
| Shell 回归 | 3 通过 |
| Rust / Python Golden Vectors | 4 组逐记录 Digest、编码字节、最终 Revision 一致 |
| `cargo clippy --workspace --all-targets` | 通过；新代码无 Clippy 警告，已有宏兼容性及 async-recursion 警告保留 |
| `cargo fmt --check` / `git diff --check` | 通过 |

原有 CLI 对比用例需要另行准备上游基准二进制，并通过 `--ignored` 执行，本次没有运行它们。
没有在 Windows/macOS 或 Rust 1.89 上实机执行；仓库 CI 保留这些平台及 MSRV 矩阵。
`sha2 0.10.9`、`cpufeatures 0.2.17` 的许可均为 MIT OR Apache-2.0。
Windows 大小写冲突采用保守拒绝；控制字符文件名只在支持的平台执行文件系统用例，
编码单元测试在所有平台检查完整向量。

## 覆盖对应关系

| P1 验收项 | 测试证据 |
| :--- | :--- |
| HASH 内容变化/恢复、Manifest/Lock 原始字节、路径搬迁、Git 独立性 | `tests/content_revision.rs` 的 content、lockfile、copied、git 用例 |
| SRC 所有 Target、嵌套组、typed sources、glob、include、去重 | all_targets / files_are_sorted / empty_include 用例 |
| SRC 文件缺失、越界、链接、特殊文件、不可读 | missing_sources / escaping / symlinks / unreadable 用例 |
| ENC 字节布局、排序、Unicode/空格/换行、二进制、空 Lock | `golden.json` + Rust 协议单元测试 + `reference.py` |
| ADD-01..05 独立性 | CLI 清空 PATH，依赖不存在，非法 Bender.local；Engine 无 CLI 初始化；父配置变化不改变子包身份 |
| ADD-16..20 所有权 | nested_packages / explicit_nested / missing_sources 等用例 |
| 初版 `.f` 规则（已被 Q1 修订替代） | raw_bytes / independently_declared / literal_names / ordinary_source_commands 用例 |
| 常见并发修改 | 元数据变化/删除检测单元测试；实现读前读后检查 |

上述测试函数中包含多个场景；不把 33 个测试函数等同于整个 122 项 P1–P4 计划已完成。
没有执行 P4 大规模性能 Benchmark。元数据检测不是原子快照，不保证抵御所有并发写入。

## Q1 修订时的待复验清单（历史）

- [ ] 确认并复用现有 Filelist Parser；纳入 Filelist 本身及解析出的自有 Source/Include，保持普通构建语义。
- [ ] 更新旧 raw_bytes / independently_declared / literal_names 等用例中与新语义冲突的断言，保留仍适用的测试。
- [ ] 执行 FLIST 系列适用用例，明确嵌套及未知语法支持范围；补充 Filelist Golden fixture 并进行 Rust/Python 对照。
- [ ] 重跑下列 P1 验证命令并记录真实结果；旧开发版涉及 Filelist 的 Revision 重新计算。

## 复现

```sh
export CARGO_HOME="$PWD/target/cargo-home"  # 当前执行环境的默认 Cargo 缓存目录不可写
export CC=clang CXX=clang++
cargo build --locked
cargo build --locked --no-default-features
cargo test --locked --no-default-features --lib --test content_revision
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets
cargo fmt --check
NO_COLOR=1 BENDER="$PWD/target/debug/bender" bash tests/run_all.sh
python3 tests/content_revision/reference.py
```

执行日志位于本地 `target/p1-*.log`，作为构建产物不提交。

## Q1 修订验证（2026-11-28）

已抽取并复用 config.rs 的现有 Filelist Parser；Engine 在打开 Filelist 前检查文件类型、
所有权和内部路径，在 Parser 路径前缀处理前检查显式绝对路径和越界。
文件列表及解析出的自有 Source/Include 纳入全部 Target 的输入。

新增失败测试在旧实现上实际失败 2 项（缺失输入、越界引用）；实现后 32 个集成测试通过。
工作区 88 项通过，原有 57 个 CLI 对比用例和 1 个 doctest 仍忽略。
无默认功能 lib + 集成测试 21 + 32 项通过；默认构建和 3 项 Shell 回归通过。
Golden 增至 5 组，原有 4 组不变。日志：target/p1-revised-*.log。

Parser 按空白分词，支持 +incdir+ 和 +define+；未知 + 选项忽略。
不递归解析 -f，它被当作普通源文件名；不新增 EDA 方言能力。
测试覆盖相对路径、环境变量、非激活 Target、去重、未知选项、
缺失/非法编码、越界/嵌套包、链接和特殊文件。Python 仅验证确定的输入集合及编码。
Windows/macOS 与 Rust 1.89 仍需 CI 实机验证，不将 Linux 结果视为这些门禁已通过。
