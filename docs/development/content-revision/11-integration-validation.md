# P1–P4 集成与验证记录

日期：2026-11-28。本记录补充 P1 历史记录，描述当前实现及实际验证边界。

## 交付状态

- P1：Q1 Filelist 修订完成；原始 Filelist 和现有 Parser 识别的包内 Source/Include 均参与 Hash。
- P2：授权 Update、目标内容 Snapshot、Clone 显式解锁、Audit 类型判断和统一原子 Writer 已实现。
- P3：显式只读 Verify/Verified Revision、普通消费命令矩阵及单命令缓存已实现。
- P4：Linux 回归、Rust 1.89、旧版兼容实验、性能记录与用户文档已完成。
- **Windows/macOS 实机验证仍待 CI；发布前必须确认这些平台门禁。** 本机结果不替代该门禁。P5 不属于本次交付。

内部协议仍为 sha256-v1；Q1 之前涉及 Filelist 的开发版结果须重新计算。该记录不宣告正式发布或取消协议冻结要求。

## 实现与提交

| 提交 | 范围 |
| --- | --- |
| d5f7513 | P1 独立引擎、Filelist 收集、CLI、Golden 与测试 |
| 2174bd2 | Source/Revision 类型检查、原子替换、相同字节不重写 |
| 7ca7c62 | Update 授权范围、范围外校验、Git-owned Path 目标准备 |
| b0bef31 | Snapshot/Clone/Audit，延后版本选择状态持久化 |
| 86405d5 | 显式只读验证、Strict、Verified Revision、单命令缓存 |
| 0f38159 | 消费命令按 Scope 校验、输出及文件保护 |
| d0af20f | P4 回归发现的目标内容、忽略输入及多级 Path 修复；纯 Git 初始化优化 |
| af0d5a9 | 并行错误路径测试统一初始化；共享依赖 Hash 次数断言 |

P4 回归额外发现并修复：

1. Snapshot 目标 Checkout 的受管理内容可能已被修改。现在核对目标 HEAD 与受管理文件状态，失败发生在版本选择状态提交前。
2. .gitignore 忽略的文件仍可能是显式受管理输入。Strict Git 检查覆盖这些未提交生成文件。
3. Git 包内两层 Path 子依赖读取临时 Manifest 时，原有路径未相对所属包展开。现在按所属包目录 prefix，三层 Clone→新 Git Commit→Snapshot→Strict Verify 用例通过。
4. 无 Path 输入时，不创建无用的目标准备 Runtime；相同 Lock 字节直接只读返回。

最终并行回归还发现了 diagnostics 全局 renderer 与新增错误路径单元测试的初始化竞争。
现统一测试初始化入口；生产代码不变，独立 Engine 集成测试仍不初始化 CLI。
修复后重复运行 30 轮默认并行单元测试，并重跑完整工作区及 Rust 1.89。

未引入跨命令内容缓存、mtime/size 内容复用捷径、历史内容恢复或跨资源事务回滚。

## 实际验证

| 验证 | 结果 |
| --- | --- |
| 当前工具链 cargo test --locked --workspace | 119 通过；57 个原有 CLI 对比测试及 1 个 doctest 按原标记忽略 |
| 单独执行原有 cli_regression -- --ignored | 57 通过；使用变更前 ccc19be 二进制作基准 |
| Rust 1.89.0 cargo test --locked --workspace | 119 通过，包含 Slang；相同原有忽略项 |
| 无默认功能 lib + content_revision + content_locking | 25 + 32 + 26 = 83 通过 |
| 默认构建、无默认功能构建、Release 无默认功能构建 | 通过 |
| Shell 回归 | 3 通过 |
| Rust/Python Golden | 5 组一致，原有 4 组不变 |
| Clippy / fmt / diff whitespace | 通过；保留原有宏及 async-recursion 警告，新代码无新增 Clippy 警告 |

测试函数数不等于计划中的场景数。tests/content_locking.rs 的 27 个函数含多组子场景，覆盖：

- 全量/选择性/递归/共享依赖/new-only/no-checkout 更新；
- 计算错误、非法旧前缀、范围外 Mismatch 与 Unlocked、原子替换失败；
- 提交前失败保留旧 Lock，提交后 Checkout 失败保留新 Lock；
- Clone 解锁范围、开发消费、授权重锁、Frozen、Snapshot 目标失败；
- 两级与三级依赖、子 Lock 原始字节独立、循环图拒绝；
- 全图消费、Path 多参数、Target 无关、pickle/core/link 输出保护；
- Verify 缺 Lock/Checkout、Strict Unlocked/Override/Git dirty、只读链接边界；
- 内置命令优先与未知命令插件分发；
- 单命令内唯一包 Hash 次数及共享依赖去重。

Protocol/Engine 32 个集成测试、4 个协议单元测试及 cache/Writer 单元测试另行覆盖收集、编码、并发修改等行为。
首次失败证据保存在本地 target/p1-flist-before.log、p2-*-before.log、p3-*-before.log、p4-*-before.log。
完整执行日志为 target/p1-revised-*、p2-*、p3-*、p4-*，不作为源码提交。

Rust 1.89 安装到本地 target/rustup。工具链安装成功后，rustup 的系统自更新尝试因 /usr/bin 只读而失败；
实际编译/测试使用已安装的 1.89.0，未修改系统工具链。

## 兼容与迁移

基准为本仓库 feature 前的 ccc19be，不是声称测试了所有历史发行版。

[兼容实验原始结果](./validation/2026-11-28/compatibility.json)：

- 旧版能够读取新 Lock，并执行 Checkout，但不检查 Path 内容是否改变。
- 旧版 Update 会重置 Path Revision 为 null。
- 新版对该状态普通验证警告、Strict 拒绝；显式 Update 可重新锁定。
- 纯 Git 的 Update/Checkout/Sources/Script stdout 与基准相同，日志中没有 Content Revision Hash。
- 因此要求整个工程使用支持本功能的二进制；不新增 Lockfile 字段或旧版自动门禁。
- revision / verify 同名插件被内置命令遮蔽，未知命令分发保持不变。

## 性能记录

原始数据：[performance.json](./validation/2026-11-28/performance.json)；
环境及二进制摘要：[environment.json](./validation/2026-11-28/environment.json)。

Linux x86_64，Intel Core Ultra 7 265K，Rust 1.99.1，Release、无默认功能。
基准和新版采用相同 Profile/Features。文件为实际写入的确定性内容，不使用 sparse holes。
MB/GB 为十进制；文件数指生成的 Source 数量，另有 Manifest、Lock 和一个 Header。

| Source 数 / 大小 | Revision 重复读取 | 首次读取（建议驱逐文件缓存后） | Revision 峰值 RSS | Include 扫描 |
| --- | ---: | ---: | ---: | ---: |
| 100 / 1 MB | 0.0041 s | 0.0045 s | 7,448 KiB | 0.0042 s |
| 1,000 / 50 MB | 0.0371 s | 0.0370 s | 7,340 KiB | 0.0379 s |
| 10,000 / 500 MB | 0.3102 s | 0.3069 s | 13,240 KiB | 0.3106 s |
| 50,000 / 2 GB | 1.3260 s | 1.3424 s | 38,888 KiB | 1.3596 s |

2 GB Path 依赖场景，新版 / 基准：

| 命令 | 新版 | 基准 |
| --- | ---: | ---: |
| Update | 1.3897 s | 0.0750 s |
| Checkout | 1.9826 s | 0.0366 s |
| Sources | 2.0499 s | 0.0971 s |
| Script flist | 2.2270 s | 0.2377 s |

同一工程 Root 的 Plain Revision 为 0.0020 s；含 Path 校验的 Verified Revision 为 1.9865 s。
Standalone 2 GB Package 自身的 Verified Revision（空依赖图）为 1.3647 s；两者不能混作同一场景。
Script 峰值内存为新版 224,284 KiB / 基准 223,976 KiB，包含既有脚本收集/渲染开销。
Revision 使用固定读缓冲及随文件数量增长的路径/摘要结构，没有整体载入 2 GB 文件内容。

这些是单次本机观察，不是统计性速度保证。文件 cache 驱逐使用 fsync + POSIX_FADV_DONTNEED，
属于内核建议，未清除元数据缓存，不能宣称系统完整冷启动。
后台任务、存储缓存及调度没有隔离。原始数据保留全部命令的耗时和 RSS；没有设定绝对性能门槛。

## 复现

~~~sh
export CARGO_HOME="$PWD/target/cargo-home"
export CC=clang CXX=clang++
cargo build --locked
cargo test --locked --workspace -j4
cargo test --locked --no-default-features --lib --test content_revision --test content_locking
cargo clippy --locked --workspace --all-targets -j4
cargo fmt --check
NO_COLOR=1 BENDER="$PWD/target/debug/bender" bash tests/run_all.sh
python3 tests/content_revision/reference.py

RUSTUP_HOME="$PWD/target/rustup" CARGO_TARGET_DIR="$PWD/target/p4-msrv" \
  cargo +1.89.0 test --locked --workspace -j4

BENDER_TEST_GOLDEN_BIN="$PWD/target/p4-baseline-build/debug/bender" \
  cargo test --locked --test cli_regression -- --ignored

python3 tests/content_revision/perf.py \
  --binary target/p4-new-bender --baseline target/p4-old-bender \
  --evict-file-cache --output target/p4-performance-final.json
python3 tests/content_revision/compatibility.py \
  --binary target/p4-new-bender --baseline target/p4-old-bender \
  --output target/p4-compatibility-final.json
~~~

性能脚本会在临时目录生成最多 2 GB 的测试内容，并在完成后删除。基准二进制来自 git archive ccc19be
的独立目录构建；新版对应 d0af20f。两者均使用 cargo build --locked --release --no-default-features。
Windows/macOS CI、正式协议冻结与发布仍应按计划逐项确认。
