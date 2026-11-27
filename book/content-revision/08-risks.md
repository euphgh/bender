# 8. 风险与待确认事项

## 8.1 开放问题

| ID | 问题 | 现状/风险 | 建议 |
| :--- | :--- | :--- | :--- |
| Q6 | Windows 大小写不敏感 | P1 采用保守冲突检查，Windows 实机验证仍待执行 | 同一包内大小写折叠后冲突的不同拼写报错，编码仍保留原始大小写，避免任意选择别名 |
| Q7 | Windows 原子替换 | `NamedTempFile::persist` 目标存在时行为与 Unix 不同 | 封装平台分支，加 Windows CI 用例 |
| Q8 | 哪些命令必须校验 | 原文只列 checkout/sources/script/path；pickle/packages/config 未提 | 校验 checkout/sources/script/path/pickle/verify/revision --verify；snapshot/update 不校验 |
| Q9 | 旧版 Bender 读到新格式的行为 | 未实测；可能忽略或重置为 null | 发布前用上一版二进制做兼容实验，写入迁移说明 |
| Q10 | 新命令名与插件冲突 | `external_subcommand` 会把未知命令交给插件 | `revision`/`verify` 加入后遮蔽同名插件；发布说明提示 |
| Q11 | 引入 `sha2` | P1 已添加 `sha2 = "0.10"`（锁定 0.10.9） | 许可为 MIT OR Apache-2.0；本机 Rust 1.99 验证通过，1.89 待 CI 验证 |
| Q12 | 内部是否已有旧 `sha256:` Lockfile | 用户确认不存在，这是新功能 | 直接使用 `sha256-v1:`，旧前缀按 Unsupported 拒绝，无迁移兼容负担 |

## 8.2 风险

| 风险 | 影响 | 缓解 |
| :--- | :--- | :--- |
| 协议字节不一致（NUL、排序、二进制/hex、`sha256-v1`） | 跨版本/跨语言 Revision 不同，锁定失效 | Golden Vector + Python 参考 + 协议冻结 |
| 现有工程含 symlink/外部路径/嵌套 Monorepo | 升级后无法计算 Revision | 明确错误、迁移文档、灰度发布；ADD-18/20 覆盖 |
| Include Directory 扫描过大 | 构建时间明显增加 | 文档约束 + 性能测试 + 单命令缓存；必要时后续增量缓存 |
| Lockfile 写入被破坏 | 丢失锁定信息 | 临时文件 + rename + 失败保留旧文件测试 |
| 旧版 Bender 覆盖新字段 | 锁定状态被重置 | 版本门禁 + 文档 + Q9 实测 |
| 为性能引入弱缓存 | 完整性校验被静默削弱 | v1 禁止 mtime/size 跨命令缓存；正确性优先 |
| 新命令遮蔽插件 | 现有工作流中断 | 发布说明；必要时兼容别名 |
| Engine 依赖 Resolver | 无法独立计算/贡献上游 | API 边界评审；P1 独立性测试 |
| Snapshot 目标 Checkout 未物化或本地内容与目标 Git 内容不同 | 锁定错误的 Path Revision | 按目标 Source 计算、写入前检查；ADD-33、LOCK-24 |
| 选择性 Update 范围与 Resolver 不一致 | 隐式接受变化或误拒绝 | 复用 `keep_locked`；LOCK-20 子用例 |
| Lockfile 提交后 Checkout 失败 | 实际依赖可能不满足新锁定状态 | 保留新 Lock、返回非零；重新 Checkout/Verify；LOCK-23、HASH-19 |
| Filelist Parser 复用时丢失原始路径、跨边界或遗漏已识别输入 | 锁定覆盖不完整或越界 | 保留路径来源、复用所有权检查、FLIST；明确未知语法限制 |
| 旧 P1 与修订后 Filelist 规则共用开发期 `sha256-v1:` | 旧开发版 Revision 不可直接复用 | 正式冻结前完成修订与复验；重新计算相关 Revision，不提供旧草案兼容 |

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

## 8.4 开发前必须冻结

- 文件集合收集规则（显式 Source、Include 扫描、嵌套 Package 边界）；
- Package 所有权规则；
- 路径规范化；
- 文件类型规则；
- SHA-256 与 Canonical Encoding；
- `sha256-v1:` 字符串格式与解析。

这些内容一旦投入工程使用，修改成本远高于 CLI 或校验策略。
正式冻结后任何协议语义变更必须升级版本并定义迁移方案。Q1 是冻结前内部修订例外；旧 P1 相关 Revision 须重新计算。
