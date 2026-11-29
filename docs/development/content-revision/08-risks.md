# 8. 风险与待确认事项

## 8.1 开放问题

当前无未决设计问题。Q1–Q12 已完成决策或转入阶段性风险；后续仅在实现/验证发现实际语义冲突时重新开启。

## 当前验证进展（2026-11-28）

Q1 修订、Q7 原子 Writer 的 Linux 测试、Q8 命令/Clone 集成、Q9 变更前版本兼容实验、
Q10 插件分发与 Q11 Rust 1.89 完整工作区测试均已执行。
Q6 及 Q7 的 Windows/macOS 实机验证仍待 CI；风险表保留为发布审查依据。
详情和实测限制见 [集成验证记录](./11-integration-validation.md)。

## 8.2 风险

本节记录已确定设计下的实现、验证与发布风险，不作为前置设计阻塞项。若对应阶段测试暴露规范无法实现或语义冲突，再重新开启设计讨论；阶段验收门禁仍须满足。

| 风险 | 影响 | 缓解 |
| :--- | :--- | :--- |
| 协议字节不一致（NUL、排序、二进制/hex、`sha256-v1`） | 跨版本/跨语言 Revision 不同，锁定失效 | Golden Vector + Python 参考 + 协议冻结 |
| 现有工程含 symlink/外部路径/嵌套 Monorepo | 升级后无法计算 Revision | 明确错误、迁移文档、灰度发布；ADD-18/20 覆盖 |
| Include Directory 扫描过大 | 构建时间明显增加 | 文档约束 + 性能测试 + 单命令缓存；必要时后续增量缓存 |
| Lockfile 写入被破坏 | 丢失锁定信息 | 临时文件 + rename + 失败保留旧文件测试 |
| Q9：旧版 Bender 读取或覆盖新字段（P4/发布） | 锁定状态被重置或旧工具无法读取 | 发布前用上一版二进制验证读取、Checkout、Update、再由新版读取；记录迁移说明，必要时评估版本门禁 |
| 为性能引入弱缓存 | 完整性校验被静默削弱 | v1 禁止 mtime/size 跨命令缓存；正确性优先 |
| Q10：新内置命令遮蔽同名插件（发布） | 现有工作流需迁移 | 内置命令优先；发布说明提示；不新增兼容别名或修改插件查找协议 |
| Engine 依赖 Resolver | 无法独立计算/贡献上游 | API 边界评审；P1 独立性测试 |
| Snapshot 目标 Checkout 未物化或本地内容与目标 Git 内容不同 | 锁定错误的 Path Revision | 按目标 Source 计算、写入前检查；ADD-33、LOCK-24 |
| 选择性 Update 范围与 Resolver 不一致 | 隐式接受变化或误拒绝 | 复用 `keep_locked`；LOCK-20 子用例 |
| Lockfile 提交后 Checkout 失败 | 实际依赖可能不满足新锁定状态 | 保留新 Lock、返回非零；重新 Checkout/Verify；LOCK-23、HASH-19 |
| Filelist Parser 复用时丢失原始路径、跨边界或遗漏已识别输入 | 锁定覆盖不完整或越界 | 保留路径来源、复用所有权检查、FLIST；明确未知语法限制 |
| 旧 P1 与修订后 Filelist 规则共用开发期 `sha256-v1:` | 旧开发版 Revision 不可直接复用 | 正式冻结前完成修订与复验；重新计算相关 Revision，不提供旧草案兼容 |
| Q6：Windows/macOS 路径大小写及 Unicode 边界（P1/P4） | 跨平台输入识别不一致 | 保留 P1 保守冲突拒绝与原始大小写编码；跨平台 CI 验证，发现差异再评估规则 |
| Q7：Windows 已有 Lockfile 的原子替换（P2） | 替换失败或旧文件受损 | 优先跨平台实现；测试已有目标替换、失败保留旧文件；仅在实测必要时引入平台分支 |
| Q11：锁定的 sha2 依赖树与 MSRV（P1/P4） | Rust 1.89.0 构建/CI 失败 | 保留 sha2 0.10（P1 锁定 0.10.9）；运行锁定依赖的 MSRV CI，失败时定位具体 crate，不预先更换算法或库 |
| Q8：Clone 显式解锁范围或 Writer 接入不正确（P2） | 无关依赖被解锁、旧 Lock 被覆盖、开发工作流受损 | §3.15；CLONE 系列，审计所有写入入口 |
| Q8：旧代码用 revision 是否为空推断 Source（P2） | Path Content Revision 被当作 Git Hash | 按 Source 分类，审计 Audit/Resolver 等调用点；CMD-07 |
| Q8：命令公共前置流程绕过校验或产生只读副作用（P3） | 未验证产物或 Verify 修改工作区 | 命令 Scope/Policy、提前只读分支、CMD 系列 |

## 8.3 决策记录

| 日期 | 决策 | 决策人 | 备注 |
| :--- | :--- | :--- | :--- |
| 2026-11-27 | Q1 初版：只 Hash `.f` 原始字节；Q12：无旧格式存量 | 用户 | P1 初版输入；Q1 已被下述修订替代，Q12 不变 |
| 2026-11-27 | 绝对声明拒绝；内部路径隐式排除、显式拒绝；Windows 大小写冲突保守拒绝 | P1 实现选择 | Windows/macOS 尚未实机验证；其余开放项留待 P2/P3 |
| 2026-11-27 | Q2：保留 Snapshot CLI/Git 工作流；维护受影响 Path 子依赖 Revision，不接受无关变化 | 用户 | [§3.8](./03-lockfile.md#38-snapshot-行为)、[§4.7](./04-cli.md#47-bender-snapshot)、ADD-33 |
| 2026-11-27 | Q3：复用 `keep_locked`；范围内接受、范围外校验；Mismatch 写入前失败 | 用户 | [§4.3](./04-cli.md#43-bender-update)、LOCK-20 |
| 2026-11-27 | Q4：前置检查失败保留旧 Lock；原子写入后 Checkout 失败不回滚 | 用户 | [§3.10](./03-lockfile.md#310-写入安全)、§4.3.5、LOCK-21..24 |
| 2026-11-27 | Q5：Root Revision 反映自身 Lockfile 原始字节；验证独立 | 用户 | [§4.8](./04-cli.md#48-bender-revision)、HASH-17..20 |
| 2026-11-27 | Q1 修订：Hash Filelist 原始字节及 Bender Parser 识别的自有 Source/Include，复用现有语义；冻结前继续使用 `sha256-v1:` | 用户 | [§2.3.1](./02-specification.md#231-external-filelistsq1)、FLIST；P1 待修订及复验 |
| 2026-11-27 | Q6/Q7/Q9/Q11：设计已明确，分别转入平台验证、P2 实现、发布兼容及 CI 风险 | 用户 | §8.2；按阶段验收，失败时再评估设计 |
| 2026-11-27 | Q10：内置命令优先，未知命令保留插件分发；无兼容别名 | 用户 | [§4.1](./04-cli.md#41-命令行为总览)，发布说明 |
| 2026-11-27 | Q12：无旧 `sha256:` 存量，重复问题关闭 | 用户 | [§2.12](./02-specification.md#212-revision-格式与协议版本)；旧前缀拒绝 |
| 2026-11-28 | Q8a：按命令职责确定校验范围；消费类全图、Path 指定范围、显式 Verify 只读，其他命令按专用策略 | 用户 | [§4.11](./04-cli.md#411-哪些命令执行校验)、CMD |
| 2026-11-28 | Q8b：Clone 采用方案 B，原有操作范围显式解锁为 null；普通消费警告允许，严格拒绝；授权 Update/Snapshot 恢复锁定 | 用户 | [§3.15](./03-lockfile.md#315-clone-开发态)、CLONE；不新增字段 |

## 8.4 开发前必须冻结

- 文件集合收集规则（显式 Source、Include 扫描、嵌套 Package 边界）；
- Package 所有权规则；
- 路径规范化；
- 文件类型规则；
- SHA-256 与 Canonical Encoding；
- `sha256-v1:` 字符串格式与解析。

这些内容一旦投入工程使用，修改成本远高于 CLI 或校验策略。
正式冻结后任何协议语义变更必须升级版本并定义迁移方案。Q1 是冻结前内部修订例外；旧 P1 相关 Revision 须重新计算。
