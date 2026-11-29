# 5. 实现设计

> 本章是建议实现，模块名可调整；第 2–4 章的外部语义不能改。

## 5.1 三个子系统

| 子系统 | 职责 | 禁止依赖 |
| :--- | :--- | :--- |
| A. Content Revision Engine | 文件收集、路径规范化、文件 Hash、Canonical Encoding、Revision 生成/解析、独立查询 | Resolver、Checkout、Lockfile 更新、Verification Policy、Root 依赖解析结果 |
| B. Content Locking | 为 Effective Path Dependency 计算 Revision、写入 Lockfile、迁移旧格式、维护 Update/Snapshot/Clone 写入路径 | 不决定何时拒绝不匹配依赖 |
| C. Content Verification | 读取 Expected、获取 Actual、比较、应用策略、生成诊断、接入命令 | 不修改内容，不写 Lockfile |

```text
        Content Revision Engine
          /                  \
         v                    v
 Content Locking        Content Verification
         |                    |
         v                    v
  Lockfile Writer       Dependency Access
```

禁止形成：

```text
Content Revision Engine -> Dependency Resolver -> Checkout -> Content Revision Engine
```

Engine 必须在没有 Git、没有网络、没有依赖 Checkout、没有 `Bender.lock` 的环境中独立工作。
三者可以使用同一个 Rust Module，但不得把计算、写入、校验策略混在单个函数中。
不要求拆成独立 Crate。

## 5.2 模块划分

```text
src/content_revision/
├── mod.rs        // 对外接口
├── collect.rs    // 受管理文件收集、嵌套 Package 边界
├── path.rs       // 路径规范化、边界、symlink/特殊文件检查
├── hash.rs       // 文件 Digest + Canonical Encoding v1
├── revision.rs   // ContentRevision / RevisionInfo / 解析与 Display
├── lock.rs       // Content Locking：计算并写入 Locked 结构
├── verify.rs     // VerificationStatus 与 Expected/Actual 比较
└── tests.rs      // 单元测试（或各模块内 #[cfg(test)]）
```

`src/lib.rs` 添加 `pub mod content_revision;`；
`src/cmd.rs` 添加 `pub mod revision;`、`pub mod verify;`。

## 5.3 依赖变更

- 新增 `sha2 = "0.10"`；当前 `Cargo.lock` 没有 `sha2`，只有 `blake2`。不能用 BLAKE2 替代协议要求。
- 复用已有依赖：`walkdir`、`tempfile`、`miette`/`thiserror`、`indexmap`、`serde_yaml_ng`。
- hex 编码用 `std::fmt::Write` + `{:02x}`，避免新增 crate。
- P1 已选 `sha2 0.10`（初版锁定 0.10.9）；通过锁定依赖的 Rust 1.89.0 CI 验证兼容性（Q11，§8.2），失败时再定位具体依赖。

## 5.4 核心数据类型

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContentRevision {
    digest: [u8; 32],
}

impl ContentRevision {
    pub fn from_digest(digest: [u8; 32]) -> Self;
    pub fn as_bytes(&self) -> &[u8; 32];
}

impl std::fmt::Display for ContentRevision { /* sha256-v1:<hex> */ }
impl std::str::FromStr for ContentRevision { /* 严格校验 */ }
```

```rust
pub struct RevisionInfo {
    pub algorithm: HashAlgorithm,   // Sha256
    pub protocol_version: u32,      // 1
    pub digest: [u8; 32],
}

pub struct ManagedFile {
    /// 用于确定性 Hash；`/` 分隔、相对 Package Root
    pub relative_path: String,
    /// 仅用于文件读取；不得参与 Hash
    pub absolute_path: PathBuf,
}
```

Lockfile 侧保持 `LockedPackage.revision: Option<String>`，在 Locking/Verification 模块中转换为
`ContentRevision`。v1 不要求重构全部 Git Revision 代码。

```rust
pub enum SourceKind { Git, Path, Registry }

pub enum VerificationStatus {
    Match,
    Mismatch {
        expected: ContentRevision,
        actual: ContentRevision,
    },
    Unlocked,
    /// v1.1 扩展：Locked/Effective Source 类型不一致
    SourceMismatch {
        locked: SourceKind,
        effective: SourceKind,
    },
}
```

文件不可读、Revision 非法、Package 不存在等通过 `Result::Err` 返回，不伪装成正常 Status。

## 5.5 操作模型与核心接口

| 操作 | 输入 | 输出 | 副作用 |
| :--- | :--- | :--- | :--- |
| Calculate | Package | ContentRevision | 无 |
| Lock | Package + Lockfile Context | 新的 Locked Revision | 允许更新当前 Root Lockfile |
| Verify | Package + Expected Revision | VerificationStatus | 无内容修改 |

Engine 只负责 Calculate；Locking 只在显式写入路径调用；Verification 不写文件。

```rust
// Engine：独立、只读
pub fn collect_managed_files(
    package_root: &Path,
    manifest: &Manifest,
) -> Result<Vec<ManagedFile>>;

pub fn hash_managed_files(files: &[ManagedFile]) -> Result<ContentRevision>;

pub fn calculate_content_revision(
    package_root: &Path,
    manifest: &Manifest,
) -> Result<ContentRevision>;
```

P1 实际对外入口为 `calculate(package_root)` 与 `calculate_content_revision(package_root)`。
Engine 复用 `PartialManifest`/`PartialSources` 与现有验证、glob 及 Filelist Parser。P1 初版曾保留 `.f` 字面路径并阻止展开；Q1 修订要求替换该逻辑：既保留 Filelist 原始路径（及 Parser 实际消费的受支持嵌套 Filelist），又收集展开得到的自有 Source 和 Include Directory。`calculate` 仍返回排序后的完整文件列表。

实现前确认目标版本 Parser 的入口、相对路径基准、环境变量展开、嵌套 Filelist 支持、未知语法和错误处理。复用或抽取本地解析能力，不调用依赖 Resolver 或完整 `SessionIo::sources()`。必须在解析及收集过程中保留必要的路径来源信息，区分用户显式绝对路径与 Parser 内部生成的绝对读取路径，并在打开受管理文件前落实现有所有权、越界及 symlink 约束。若 Parser 不能提供所需信息，调整共享接口而非另写独立 EDA Parser。所有 Target 均处理，普通构建语义保持不变。

`collect_managed_files` 不接收 Resolver 的 excluded roots；嵌套 Package 边界由本地 `Bender.yml`
判定（2.5）。`workspace.checkout_dir` 与 `package_links` 从 `Manifest.workspace` 读取并排除。

```rust
// Verification：策略无关
pub fn verify_content_revision(
    package_root: &Path,
    manifest: &Manifest,
    expected: Option<&ContentRevision>,
    locked_source: SourceKind,
    effective_source: SourceKind,
) -> Result<VerificationStatus>;
```

```rust
// Locking：由 update/snapshot 等授权接受入口调用；clone 使用专用解锁写入策略
pub fn lock_path_package(
    package_root: &Path,
    manifest: &Manifest,
) -> Result<ContentRevision>;
// 由 Locking 子系统调用，结果写回 LockedPackage.revision。
```

`calculate_content_revision()` 必须是独立只读操作，不要求已完成依赖解析的 Session。

## 5.6 与现有代码的落点

| 文件/位置 | 现状 | 需要的改动 |
| :--- | :--- | :--- |
| `src/config.rs` `Manifest`/`Sources`/`SourceFile` | 保留所有 Target 下的源文件与 include dirs | 只读遍历；不新增解析器 |
| `src/config.rs` `LockedPackage.revision` | `Option<String>` | 保持；Path 分支存 `sha256-v1:...` 或 Unlocked null |
| `src/config.rs` `LockedSource` | `Path`/`Git`/`Registry` | 不变；按类型决定 Revision 与校验 |
| `src/resolver.rs` Path 分支 | `LockedPackage { revision: None, .. }` | 调用 Locking 计算 Content Revision |
| `src/resolver.rs` `register_dependencies_in_lockfile` | Path Source 不读取 revision | 保持；不得当 Git hash 用 |
| `src/lockfile.rs` `write_lockfile()` | `File::create` 直接覆盖 | 序列化比较；临时文件 + 原子 rename |
| `src/lockfile.rs` `read_lockfile()` | 把 Path 转为绝对路径 | Hash 时重新相对化，绝不能用绝对路径 |
| `src/cmd/update.rs` `run_plain()` | 写 Lockfile 后 checkout | 复用 `keep_locked`；范围内接受、范围外校验，新增依赖锁定；全部必要检查成功后写入（§4.3） |
| `src/cmd/snapshot.rs` | 自己读/写 Lockfile，Path 写 `None` | 保留 Git 工作流和 CLI；复用 `write_lockfile`；受影响 Path 按目标 Source 计算 Revision，不再写 `None`；保留无关依赖（§3.8） |
| `src/cmd/clone.rs` | 写 Bender.local 和 Lockfile，目标及 Path 子依赖写 None | 保留显式解锁语义；范围受限，统一原子 Writer，前置检查先于持久化（§3.15） |
| `src/cmd/audit.rs` | 用 version/revision 是否为空推断 Path/Git | 按 Source 类型判断，正确展示 Content Revision；不强制内容校验 |
| `src/sess.rs` `Session::load_locked()` | 加载锁定依赖 | 保留共享加载，校验由命令 Scope/Policy 驱动 |
| `src/sess.rs` `SessionIo::checkout()` Path 分支 | 直接返回路径 | 保持可复用；消费入口按命令 Scope 校验，禁止底层无条件校验 |
| `src/cli.rs` `Commands` | 17 个命令 + 插件 | 新增 `Revision`、`Verify`；`revision` 提前分发 |
| `src/cli.rs` Lockfile 缺失的隐式 update | 多数命令会触发 | `verify`/`revision --verify` 必须拦截 |
| `src/cmd/revision.rs` | 不存在 | 新增：单行 Revision；`--verify`、`--files`、`--json`（MAY） |
| `src/cmd/verify.rs` | 不存在 | 新增：默认/严格校验 |
| `src/cmd/path.rs` | 打印前可能 checkout | 打印前校验目标 Path 依赖 |
| `src/cmd/sources.rs` / `script.rs` | 先构造结果再写 stdout | 写 stdout 前完成全图校验 |
| `src/cmd/pickle.rs` / `fusesoc.rs` | 读取/生成产物 | 普通模式写产物前校验；fusesoc --single 保持 Root-only |
| `src/cli.rs` package_links 公共前置操作 | 可能 Checkout、创建链接 | 显式 Verify/Verified Revision 提前进入只读路径；消费入口不得绕过校验 |
| `src/diagnostic.rs` | `W01`–`W18` | 新增 Unlocked/SourceMismatch 警告与稳定错误 code |
| `Cargo.toml` | 无 `sha2` | 添加 `sha2 = "0.10"` |

## 5.7 命令接入流程

命令层按 §4.11 矩阵选择 Scope（None/All/Selected）和 Mode（Normal/Strict），由共享 Verification 服务计算、比较并复用单命令缓存。具体 Rust 类型和函数名由实现决定。

```text
main()
├── Init / Completion → 提前返回
├── 定位 root_dir
├── Plain Revision / --files → 独立 Engine，计算后退出
├── load_config / Session::new（只读初始化）
├── Verify / Revision --verify → 专用只读路径
│   ├── 读取既有 Lockfile；缺失报错
│   ├── 加载锁定依赖并执行全图 Normal/Strict 验证
│   └── 返回结果或 Root Revision；不 Update/Checkout/修改 package_links
├── 其他命令 → 保留原有 lock 缺失处理与依赖准备
├── 根据命令职责选择消费校验范围或专用写入策略
├── package_links 等公共前置流程（消费路径不得绕过校验）
└── 命令分发；消费命令在内容交付/产物写入前完成所需校验
```

不得在 `SessionIo::sources()`、`checkout()` 或 `Session::load_locked()` 无条件应用普通消费校验；它们也服务于 Update/Snapshot/Clone 等不同语义。允许在共享服务中复用校验能力，但策略必须由调用入口明确选择。Path 多参数输出前校验全部指定 Package；其他消费类命令全图校验，不按 Target 裁剪。Metadata/Vendor 等不新增强制全局内容校验。

Update 在候选依赖图解析后、`write_lockfile()` 前处理 Path Revision，复用 `keep_locked`，包含 Source 一致性检查。Snapshot 以最终目标 Git Revision 对应 Path 内容计算，不能假定本地开发目录相同。Clone 保留原有目标与重新定位 Path 子依赖的 null，明确作为授权解锁而非计算错误降级。Snapshot/Clone 在目标准备及必要前置检查完成前不得持久化新的 Bender.local 或 Lockfile 版本选择状态。

P2 审计所有 Lockfile 写入入口与依赖类型判断（例如 `revision == None`、`is_some()`），包括 Audit；不得把 Content Revision 当 Git Hash。Update/Snapshot/Clone 使用统一原子 Writer。

## 5.8 Lockfile 原子写

```rust
pub fn write_lockfile(locked: &Locked, path: &Path, root_dir: &Path) -> Result<()> {
    let bytes = serde_yaml_ng::to_string(&adapted(locked, root_dir))?;
    if let Ok(existing) = std::fs::read(path) {
        if existing == bytes.as_bytes() {
            return Ok(()); // 内容相同：不落盘、不改时间戳
        }
    }
    let parent = path.parent().unwrap();
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?; // 同目录 rename
    Ok(())
}
```

优先使用现有跨平台原子替换实现，必须验证 Windows 上已有目标的替换及失败保留旧文件行为（Q7，§8.2）。仅在实测证明必要时引入平台分支；不得用不允许覆盖目标的接口替代正常更新，也不得先删除旧 Lockfile。
并发写配合 `FsLock`（`src/lock.rs`）。

原子替换是 Lockfile 的提交点。后续 Checkout 失败返回非零并保留新 Lockfile，不实施跨资源事务回滚（§3.10）。

## 5.9 性能、缓存与 TOCTOU

复杂度 `O(B + N log N)`：读文件 Hash 占主导。要求：

- 流式读取，固定 buffer，不整体载入内存；
- 只保留路径和 32 字节 Digest；
- **单次命令内**每个唯一 Path Package 原则上只 Hash 一次；
- 多阶段访问复用已验证状态（Resolve → Verify → Collect Sources → Generate Script 不应重复全量 Hash）；
- 不允许每读一个 Source File 就重算整个 Package Revision；
- Cache Key 不能只用包名，建议 canonical Package Root + Manifest 摘要；
- 同一 Package 在命令期间被修改 → 失效缓存或终止；
- v1 不做跨命令持久化缓存；
- 禁止用 mtime/size 判断内容未变；
- 允许并行 Hash 不同文件，但编码顺序固定；v1 先串行；
- 纯 Git 工程不得扫描 Git Package 源文件；
- 校验由命令策略统一驱动，在消费内容交付/产物写入前完成；新访问路径不得绕过，显式只读 Verify 不进入有副作用的公共初始化流程。

并发修改检测：读前/读后比较关键元数据（长度、mtime、inode），异常返回 `ConcurrentModification`。
这只能检测常见情况，不提供原子快照保证。Verification 只能证明**读取时**内容符合 Expected；
验证完成到 EDA 工具实际读取之间仍可能变化。不宣称 Package 被物理冻结；调用者需保证构建期间源码稳定。

## 5.10 平台注意事项

- Windows：路径分隔符统一为 `/`；`dunce::canonicalize` 处理 `\\?\` 前缀。
- Windows：不同拼写在大小写折叠后冲突时保守报错；编码不改变原始大小写；Windows/macOS 及 Unicode 边界按 §8.2（Q6）验证。
- Unix 非 UTF-8 文件名：`to_str()` 失败必须报 `InvalidPathEncoding`，不能 lossy 转换。
- 换行：二进制读取，不转换 CRLF。
- 权限：只影响可读性，不参与 Hash。

## 5.11 不要做的事

- 不要重新实现 Manifest/SourceGroup 解析器；
- 不要把绝对路径、`..` 或 symlink 解析结果写入 Hash 输入；
- 不要用 mtime/size 做“内容未变”的捷径；
- 不要在 Mismatch 时自动 update/checkout；
- 不要在 `bender revision` 里解析 Lockfile 的依赖语义、解析依赖或访问网络；自身 Lockfile 原始字节必须读取并参与 Hash；
- 不要修改子 Package 的 Lockfile；
- 不要把 Content Revision 当 Git hash；
- 不要把 Verification Policy 写进 Engine；
- 不要为了支持 Path Revision 改变 Snapshot 的 Git 语义。
