# 6. 开发计划

**2026-11-28 状态**：P1–P3 已实现；P4 Linux、Rust 1.89、兼容实验与性能验证已完成。Windows/macOS 实机 CI 为未完成的发布门禁。见 [集成验证记录](./11-integration-validation.md)。

## 6.1 阶段划分

| 阶段 | 目标 | 范围 | 退出标准 |
| :--- | :--- | :--- | :--- |
| P1 Standalone Content Revision | 独立内容标识 | 收集、所有权、路径、SHA-256、编码、`sha256-v1`、`bender revision`、Golden Vector | 无 Git/网络/Checkout/Lock 也能计算；与 Resolver 零依赖 |
| P2 Lockfile Integration | 接入锁定 | Path Revision 序列化、Update、Snapshot、Clone、Unlocked 迁移、确定性原子写、Source/Revision 一致性 | 授权范围内 Path 自动锁定；范围外校验；前置失败保留旧 Lock；Git 行为不变 |
| P3 Verification Integration | 建立校验 | Verification Status、默认严格策略、Checkout/Sources/Script/Path/Pickle/Fusesoc、Override、`verify`、`revision --verify` | Mismatch 阻断输出；Strict 完整；Verified Revision 可用 |
| P4 Regression & Optimization | 兼容与性能 | 多级依赖、Git 回归、Session 复用、性能、文档、`--files` | 全部回归通过；性能归档；用户文档完成 |
| P5 Optional Upstream | 可选上游贡献 | 独立贡献 Engine、Opt-in 配置、策略调整、SBOM | 不属于内部交付前置条件 |

Phase 1 必须完全独立于 Path Dependency Locking。Phase 5 不得修改已发布的 Protocol v1。

## 6.2 Phase 1 — Standalone Content Revision

- Managed File Collector；
- Package Ownership（嵌套 Package 本地边界）；
- Path Normalization；
- SHA-256 与 Canonical Encoding v1；
- `sha256-v1:` Revision 类型、严格解析、`RevisionInfo`；
- `bender revision`（`--files` 为 SHOULD）；
- Golden Test Vectors + Python 参考实现；
- 独立性测试 ADD-01..05。

**P1 实现记录（2026-11-28）**：Q1 修订已实现并通过 Linux 回归，
Filelist 原始字节及现有 Parser 识别的 Source/Include 均已纳入。
32 项集成测试、工作区 88 项测试、5 组 Golden 与 Shell 回归通过。
Rust 1.89 已通过完整工作区测试；Windows/macOS 待 CI。完整记录见 [P1 验证记录](./10-p1-validation.md)。

**退出**：Q1 修订实现完成且 FLIST 系列适用用例通过；`cargo test --workspace` 通过；Rust/Python Golden 一致；`bender revision` 在无 Git、无 Lock、
断网、依赖未 Checkout 的工程中可用；Engine 不引用 Resolver/Checkout/Session。

## 6.3 Phase 2 — Lockfile Integration

- Path Revision 序列化与解析（`sha256-v1:`；旧 `sha256:` 拒绝或显式迁移）；
- `src/resolver.rs` Path 分支接入 Locking；
- Update 集成：复用 `keep_locked` 支持全量、选择性、递归和 `--new-only`；范围内接受、范围外校验，写前完成全部必要检查；
- Snapshot：保留 CLI 和 Git 工作流；维护受影响 Path 子依赖的目标内容 Revision，允许原有 Source 重新定位，不接受无关变化，不改子 Lock；
- 原子写入后 Checkout 失败不回滚；前置失败保留旧 Lock，不提前持久化 Snapshot/Clone 版本选择状态；不实现完整事务回滚；
- Clone：原有范围内显式解锁为 Path null；统一 Writer，保留无关依赖；审计 Audit 等 Source 类型判断；
- Unlocked（Legacy/Clone）迁移与授权重新锁定；
- 确定性序列化、内容相同不重写、原子写；
- Invalid/Unsupported Revision 不静默覆盖；
- 测试 LOCK（含 LOCK-20 子用例、LOCK-21..24）、HASH-17..20、ADD-06..15、ADD-21..26、ADD-33 子用例、CLONE-01..08、CMD-07。

**退出**：授权更新及新增 Path 写 `sha256-v1:`（Clone 显式解锁除外）；范围外 Unlocked 保留；前置失败保留旧 Lock、提交后 Checkout 失败保留新 Lock；Clone/Snapshot/Update 统一 Writer；移动/重复生成内容一致；Git 回归通过。

## 6.4 Phase 3 — Verification Integration

- `VerificationStatus` 与策略分层；
- 默认严格校验；
- Checkout 集成；
- Sources、Script、Path、Pickle、普通 Fusesoc 集成；命令矩阵、Target 无关全图校验与 Path 指定范围；
- 显式 Verify/Verified Revision 在隐式 Update、Checkout、package_links 修改前进入只读路径；
- 元数据、Vendor、Fusesoc --single、插件保留各自原有语义；
- Local Override：Declared/Locked/Effective Source，`SourceMismatch`；
- `bender verify` / `--strict`；
- `bender revision --verify`；
- Mismatch / Unlocked / SourceMismatch 诊断；Clone 开发态普通消费允许、Strict 拒绝；
- 测试 ADD-07..15、ADD-27..32、LOCK、CMD-01..10、CLONE-03..05。

**退出**：Mismatch 时 stdout 无有效脚本/路径；Strict 拒绝未锁定与 Override 不一致；
`revision --verify` 失败无 Revision 输出、成功与 `revision` 一致。

## 6.5 Phase 4 — Regression & Optimization

- 多级依赖 A/B/C 与子 Lock 独立性；
- 循环依赖与内容自引用；
- Git 回归 GIT-01..10；
- Local Override、checkout_dir、package_links；
- Session 内 Revision 复用与 Hash 次数统计；
- 性能 Benchmark；
- 用户文档与迁移说明（`book/src/` 的 commands/lockfile/dependencies）；
- `bender revision --files` 调试接口。

**退出**：DEP/GIT/ADD 全部通过；性能数据归档；文档评审通过。

平台及发布风险按阶段验证：P1/P4 验证 Windows/macOS 路径及 MSRV 1.89.0；P2 验证已有 Lockfile 的跨平台原子替换；P4/发布前执行旧版 Bender 兼容实验并记录插件命名冲突。具体风险见 [08-risks](./08-risks.md) §8.2；不作为主体开发的前置设计阻塞项。

**后续文档重构（已确认，待实施）**：在已有 P4 用户文档基础上执行 D1 Concepts、D2 Workflows、D3 Documentation Cleanup，具体要求和验收见 [12-documentation-plan](./12-documentation-plan.md)。这是文档完善任务，不改变 P1–P4 已记录的实际验证结果或尚未完成的发布门禁。

## 6.6 Phase 5 — Optional Upstream

不属于内部版本交付前置条件。根据上游反馈可以：

- 独立贡献 Phase 1；
- 增加 Opt-in Locking 配置；
- 调整默认 Verification Policy；
- 与 SBOM 等功能集成。

原则上不得为适应上游策略修改已经发布的 Content Revision Protocol v1。

## 6.7 开发前置调研

| 项 | 需要确认 | 落点 |
| :--- | :--- | :--- |
| 1 | Manifest 如何获得未按 Target 过滤的自有 Sources（含 glob、external flists） | `src/config.rs`、`src/cli.rs` `read_manifest` |
| 2 | Source Group 嵌套类型、include dirs、`sv/v/vhd` 变体 | `src/config.rs`、`src/src.rs` |
| 3 | Resolver 如何得到已解析依赖与 Effective Source | `src/resolver.rs` |
| 4 | Lockfile 数据类型与序列化是否确定性 | `src/config.rs`、`src/lockfile.rs` |
| 5 | Update 的最佳计算/写入位置 | `src/cmd/update.rs` |
| 6 | Snapshot 的输入、输出及 Source 转换语义（#324） | `src/cmd/snapshot.rs` |
| 7 | `Bender.local` 的优先级与持久化行为 | `src/cli.rs` 配置链、resolver |
| 8 | Path Dependency 当前 Checkout 行为 | `src/sess.rs` `SessionIo::checkout` |
| 9 | 所有依赖访问命令的共享入口 | `src/sess.rs` `load_locked`/`sources` |
| 10 | 现有 Verify / Frozen / Locked 机制 | `src/cli.rs`、`src/cmd/*` |
| 11 | 现有测试的 Git/Path 回归基线 | `tests/`、`tests/run_all.sh` |
| 12 | 无旧 `sha256:` 存量（Q12 已确认）；旧前缀拒绝 | §2.12 |
| 13 | 内置命令优先（Q10 已确认），未知命令保留插件分发 | `src/cli.rs`、发布说明 |
| 14 | 纯 Git 工程是否会被新逻辑扫描 | 性能测试用例 |

**不要在未理解 Source Group 与 Session 架构前重写 Bender Source Parser。**

源码分析结果与本文档候选接口冲突时，调整内部接口或 CLI 接入方式，
不得静默改变 Content Revision 核心语义。任何影响文件集合、Canonical Encoding 或 Revision 协议的变更，
必须在正式发布前明确确认。Q1 为冻结前确认的修订，保留 `sha256-v1:`；正式冻结后改变协议语义必须升级版本。

## 6.8 Definition of Done（P1–P4 本机实现与验证完成；Windows/macOS 发布验证待 CI）

### A. Content Revision Engine（8）

- [x] 实现 Package-owned Source 收集（含 Q1 Filelist 扩展）
- [x] 覆盖所有 Target 与嵌套 Source Group（含 Q1 Filelist 扩展）
- [x] 正确收集 Include Files（含 Filelist 解析的 Include Directory）
- [x] 支持可选的 `Bender.lock`
- [x] 实现确定性 Canonical Encoding v1
- [x] 通过 Rust/Python Golden Test Vector（含 Filelist fixture）
- [x] Engine 可独立于 Resolver/Checkout 使用
- [x] Revision 协议具有明确版本标识（`sha256-v1:`）

### B. Lockfile Integration（7）

- [x] 新增/授权更新 Path 自动生成 Content Revision，Clone 显式解锁例外
- [x] 复用原有 `revision` 字段
- [x] 支持旧版 Lockfile 迁移
- [x] Update 写入前失败保留旧 Lockfile；写入后 Checkout 失败保留新 Lockfile
- [x] 保持 Git Revision 原有行为
- [x] Update/Snapshot/Clone 全部写入路径统一原子 Writer，保持 Source 与 Revision 类型一致，Audit 正确分类
- [x] 纯 Git 工程不产生无必要的源文件扫描

### C. Verification & CLI（8）

- [x] Checkout 强制校验已锁定的 Path Dependency
- [x] Sources/Script/Pickle/Fusesoc/Path 按命令矩阵校验后输出，其他命令不被误拦截
- [x] 实现只读 `bender revision`
- [x] 实现 `bender verify` 与严格模式；拒绝 Clone/Legacy Unlocked，避免公共前置副作用
- [x] Revision Mismatch 不触发自动 Update
- [x] Locking 与 Verification Policy 完全解耦
- [x] 临时 Local Override 不被报告为已锁定且一致
- [x] `bender revision --verify` 可直接供构建系统使用

### D. Correctness & Quality（8）

- [x] 验证多级依赖与子 Lockfile 独立性
- [x] 检测循环依赖及内容自引用
- [x] 通过既有 Git 功能回归测试
- [x] 完成性能与内存 Benchmark
- [x] 完成用户文档及迁移说明
- [x] 嵌套 Package 所有权边界明确且可测试
- [x] 默认严格锁定满足内部工程需求
- [x] 后续可在不改变 Hash 协议的前提下增加 Opt-in 策略

未完成的发布验证：

- [ ] Windows/macOS 实机测试及 Windows 已有 Lockfile 原子替换验证。
- [ ] 正式发布前协议冻结与发布审阅；不把本机验证等同于正式发布。

## 6.9 提交策略

- P1 独立提交：Engine + 单元测试 + `revision`；
- P2 按“解析 → update → snapshot → clone/audit → 统一原子写”拆分；
- P3 按命令逐个接入，每个命令附集成测试；
- P4 回归、性能、文档单独提交；
- 每个提交保持 `cargo test --workspace`、`cargo clippy` 通过。

## 6.10 本地构建与测试

```sh
export CC=clang
export CXX=clang++

cargo build
cargo build --no-default-features
cargo test --workspace
cargo clippy
cargo fmt --check
NO_COLOR=1 BENDER="$PWD/target/debug/bender" tests/run_all.sh
```

系统默认 `g++` 为 9.5，不满足 C++20；本机统一显式使用 clang。
