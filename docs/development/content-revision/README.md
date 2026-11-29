# Bender Content Revision 开发文档（v1.1）

本目录面向实现、测试和评审人员，保存规范、历史决策及验证证据。日常使用请阅读英文用户手册：

- [Content Revision](../../../book/src/content_revision.md)：身份、输入覆盖及边界；
- [Content Locking](../../../book/src/workflow/content_locking.md)：可执行的 Path 锁定、迁移与产物记录流程；
- [Command Reference](../../../book/src/commands.md) 与 [CI](../../../book/src/workflow/ci.md)。

D1–D3 文档整合已完成，实际提交、DOC-01～DOC-09 验收与剩余门禁见
[13-documentation-validation](./13-documentation-validation.md)。12 保留原始任务书，其“待实施”是创建时状态，不覆盖本记录。

> 本目录是 **Path Dependency Content Locking** 的唯一开发依据。
> 已合并原需求文档与 v1.1 修订说明，不再区分 v1.0/v1.1 两份文档。

| 属性 | 内容 |
| :--- | :--- |
| 功能名称 | Path Dependency Content Locking |
| 规范版本 | v1.1 |
| Revision 格式 | `sha256-v1:<64 lowercase hex>` |
| 文档状态 | P1–P3 已实现；P4 Linux/MSRV/兼容/性能验证完成，Windows/macOS 待 CI |
| 目标代码 | Bender `0.32.1`，Rust edition 2024，MSRV 1.89.0 |
| 开发目标 | 优先满足内部工程的锁定、完整性校验与产物追踪；保留上游贡献能力 |

## 一句话定义

> Content Revision 是对一个 Package **自身受管理内容**（`Bender.yml`、源文件、include 文件、
> 可选的 `Bender.lock`）做确定性 SHA-256 得到的、不依赖 Git 的身份标识。

三个原则：

- **Identity**：Revision 只描述 Package 自身内容；
- **Locking**：Lockfile 记录当前工程接受的依赖 Revision；
- **Verification**：使用依赖时校验实际内容，只有显式 Update 或 Snapshot 在各自授权范围内才能接受新 Revision；Clone 可在其授权范围内显式解锁进入开发态，严格校验拒绝未锁定依赖。

## v1.1 关键变更

| ID | 变更 | 落地章节 |
| :--- | :--- | :--- |
| CHG-01 | 拆分为 Engine / Locking / Verification 三个子系统，Engine 完全独立 | [05-implementation](./05-implementation.md) |
| CHG-02 | 默认严格锁定；不引入 `lock: true` 等 Opt-in 配置 | [01-requirements](./01-requirements.md), [04-cli](./04-cli.md) |
| CHG-03 | 分离 Calculate / Lock / Verify；引入 `VerificationStatus` | [04-cli](./04-cli.md), [05-implementation](./05-implementation.md) |
| CHG-04 | 保留 Git Snapshot 工作流，维护受影响 Path 子依赖的 Revision，不隐式接受无关变化 | [03-lockfile](./03-lockfile.md), [04-cli](./04-cli.md) |
| CHG-05 | 区分 Declared / Locked / Effective Source | [03-lockfile](./03-lockfile.md) |
| CHG-06 | 本地嵌套 Package 所有权规则，不依赖 Resolver | [02-specification](./02-specification.md) |
| CHG-07 | Revision 改为 `sha256-v1:`，协议版本覆盖收集与编码规则 | [02-specification](./02-specification.md) |
| CHG-08 | 新增 `bender revision --verify` | [04-cli](./04-cli.md) |
| CHG-09 | Lockfile 确定性与可移植性约束 | [03-lockfile](./03-lockfile.md) |
| CHG-10 | 单命令内 Revision 复用、TOCTOU 边界、性能指标 | [05-implementation](./05-implementation.md), [07-verification](./07-verification.md) |
| CHG-11 | 结构化诊断、`bender revision --files`（SHOULD） | [04-cli](./04-cli.md), [05-implementation](./05-implementation.md) |
| CHG-12 | 新增 37 项测试、5 阶段计划、扩展 DoD | [06-plan](./06-plan.md), [07-verification](./07-verification.md) |

## 本次开发确认

- Q1 已确认（修订）：`external_flists` 的 `.f` 原始字节及 Bender 现有解析机制识别的包内 Source/Include 内容均纳入 Hash，所有 Target 一致处理；不新增 EDA Filelist Parser，普通构建行为不变。见 [§2.3](./02-specification.md#23-source-files)。当前仍为内部开发、协议尚未正式冻结，继续使用 `sha256-v1:`；旧 P1 结果须按修订规则重新计算和验证。
- 不存在旧 `sha256:` 存量，本功能直接采用 `sha256-v1:`。
- Q2–Q5 已确认：Snapshot 保留原 Git 工作流（[§3.8](./03-lockfile.md#38-snapshot-行为)）；选择性 Update 复用 `keep_locked`（[§4.3](./04-cli.md#43-bender-update)）；Lockfile 提交后 Checkout 失败不回滚（[§3.10](./03-lockfile.md#310-写入安全)）；Root Revision 反映自身 Lockfile（[§4.8](./04-cli.md#48-bender-revision)）。
- P1 历史验证见 [10-p1-validation](./10-p1-validation.md)；当前交付与验证见 [11-integration-validation](./11-integration-validation.md)。

- Q8 已确认：按命令职责决定校验范围；Clone 保留现有开发工作流并显式写入 Unlocked（`null`），不新增开发态字段；Update/Snapshot 恢复锁定。见 [§3.15](./03-lockfile.md#315-clone-开发态) 和 [§4.11](./04-cli.md#411-哪些命令执行校验)。

## 文档地图

| 文件 | 内容 | 主要读者 |
| :--- | :--- | :--- |
| [01-requirements](./01-requirements.md) | 背景、目标、非目标、术语、原则、核心决策 | 所有人 |
| [02-specification](./02-specification.md) | Hash 输入集合、所有权、路径、编码协议、Revision 格式 | 实现、测试 |
| [03-lockfile](./03-lockfile.md) | Lockfile 格式、Source 语义、Snapshot/Clone、确定性、迁移 | 实现、评审 |
| [04-cli](./04-cli.md) | 命令行为、校验策略、`revision` / `verify`、诊断 | 实现、评审 |
| [05-implementation](./05-implementation.md) | 三子系统架构、API、源码落点、原子写、性能 | 实现 |
| [06-plan](./06-plan.md) | 5 个阶段、前置调研、31 项 DoD、构建命令 | 项目管理 |
| [07-verification](./07-verification.md) | 基础测试、v1.1 新增测试及 Q2–Q5 补充用例、Golden Vector、门禁 | 测试、CI |
| [08-risks](./08-risks.md) | 开放问题、风险、决策记录 | 评审、决策 |
| [09-appendix](./09-appendix.md) | Rust/Python 参考实现、字节布局示例 | 实现 |
| [10-p1-validation](./10-p1-validation.md) | P1 初版与 Q1 修订的历史验证 | 实现、测试 |
| [11-integration-validation](./11-integration-validation.md) | 当前实现、提交、测试、兼容与性能证据 | 验收、发布 |
| [12-documentation-plan](./12-documentation-plan.md) | D1–D3 原始任务书，执行结果见 13 | 文档开发、评审 |
| [13-documentation-validation](./13-documentation-validation.md) | 文档阶段提交、DOC 验收、实际执行证据与限制 | 验收、维护 |

## 阅读路径

- **需求/评审**：01 → 02 → 03 → 04 → 08
- **实现**：02 → 05 → 03/04 → 09
- **测试**：02 → 07 → 03/04
- **项目管理**：06 → 08
- **用户手册重构**：12 → 02/03/04 → 11

## 标记约定

- **MUST / 【规范】**：必须实现；修改会影响 Revision 语义或外部行为。
- **SHOULD / 【建议】**：推荐做法，可结合源码调整，不改变外部语义。
- **MAY**：可选，不属于当前交付前置条件。
- **【待确认】**：开发前需拍板，统一记录在 [08-risks](./08-risks.md)。

## 开发前冻结项

Q1 修订实现及复验完成后、正式发布或作为稳定协议投入工程使用前，应冻结 **Hash Protocol v1**：文件集合收集规则、Package 所有权、路径规范化、
文件类型规则、文件内容 Hash、Canonical Encoding。它们一旦投入工程使用，修改成本远高于 CLI 或策略调整。

## 本地构建约定

```sh
export CC=clang
export CXX=clang++
cargo build
cargo test --workspace
```

系统默认 `g++` 为 9.5，不满足 C++20；本机统一显式使用 clang。
