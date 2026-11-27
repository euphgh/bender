# 8. 风险与待确认事项

## 8.1 开放问题

| ID | 问题 | 现状/风险 | 建议 |
| :--- | :--- | :--- | :--- |
| Q1 | `external_flists` 的 `.f` 文件是否入 Hash | 已确认，2026-11-27 | 纳入 `.f` 原始字节，不展开、不纳入仅由 `.f` 引用的文件；其他独立声明仍有效 |
| Q2 | Snapshot 对 Path Dependency 的 CLI 接口 | 现有 Snapshot 主要面向 Git；Path 行为需读源码确认 | 先复用现有入口；只更新 `revision`，不改 `source.Path` |
| Q3 | 选择性 `bender update <pkg>` 的 Path 范围 | “处理全部 Path”与“不静默接受范围外变化”存在冲突 | 范围内更新；范围外重新计算校验，Mismatch 报错并提示全量 update |
| Q4 | Update 写 Lock 后 checkout 失败是否回滚 | 现有实现先写 Lock 再 checkout | 保持现状（写前已保证解析/计算成功）；强一致另开 issue |
| Q5 | `update` 后 Root Revision 变化 | Root Hash 含 `Bender.lock`，Lock 变则 Root Revision 变 | 预期行为；在用户文档中说明 Revision 同时标识内容与锁定状态 |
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

## 8.3 决策记录

| 日期 | 决策 | 决策人 | 备注 |
| :--- | :--- | :--- | :--- |
| 2026-11-27 | Q1：只 Hash `.f` 原始字节；Q12：无旧格式存量 | 用户 | 本次 P1 开发输入 |
| 2026-11-27 | 绝对声明拒绝；内部路径隐式排除、显式拒绝；Windows 大小写冲突保守拒绝 | P1 实现选择 | Windows/macOS 尚未实机验证；其余开放项留待 P2/P3 |

## 8.4 开发前必须冻结

- 文件集合收集规则（显式 Source、Include 扫描、嵌套 Package 边界）；
- Package 所有权规则；
- 路径规范化；
- 文件类型规则；
- SHA-256 与 Canonical Encoding；
- `sha256-v1:` 字符串格式与解析。

这些内容一旦投入工程使用，修改成本远高于 CLI 或校验策略。
任何变更必须升级协议版本并定义迁移方案。
