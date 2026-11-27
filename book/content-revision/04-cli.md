# 4. 命令行与校验策略

## 4.1 命令行为总览

| 命令 | Content Revision 行为 | 允许更新锁定值 |
| :--- | :--- | :--- |
| `bender update` | 计算并记录 Revision | 是 |
| `bender checkout` | 校验 Revision | 否 |
| `bender sources` | 校验后输出源文件 | 否 |
| `bender script` | 校验后生成脚本 | 否 |
| `bender path` | 校验目标依赖 | 否 |
| `bender snapshot` | 写入 Lockfile 时计算有效 Revision | 是 |
| `bender revision` | 查询 Root Package 的 Revision | 否 |
| `bender revision --verify` | 严格校验 + 查询 | 否 |
| `bender verify [--strict]` | 验证依赖锁定状态 | 否 |

`revision` 与 `verify` 需要确认是否与目标版本 CLI/插件冲突。当前 `Commands` 枚举（`src/cli.rs`）
没有这两个名字；但存在 `external_subcommand` 插件机制，新增子命令会遮蔽同名插件。

## 4.2 校验策略

命令层根据 Verification Status 决定行为，不得把策略写进 Engine。

| 状态 | 普通依赖访问 | Strict Verify | 显式 Update |
| :--- | :--- | :--- | :--- |
| Match | 允许 | 允许 | 允许 |
| Mismatch | 拒绝 | 拒绝 | 接受新值 |
| Unlocked（`null`） | 警告并允许 | 拒绝 | 计算并写入 |
| SourceMismatch | 警告并允许（保留现有行为） | 拒绝 | 仅在显式持久化时接受 |
| Calculation Error | 拒绝 | 拒绝 | 拒绝写入 |
| Invalid / Unsupported Revision | 拒绝 | 拒绝 | 拒绝，不得静默覆盖 |

Update 接受新内容时可以直接 Calculate，不必先 Verify。

Content Locking / Verification 遇到文件不存在、不可读、路径非法、Hash 失败、Revision 格式不支持时，
**不允许降级为 `revision: null`**。未锁定与计算失败必须严格区分。

## 4.3 `bender update`

功能：重新解析依赖，并接受当前 Path Dependency 的内容状态。

```text
1. 解析 Root Manifest 与完整依赖图（Git + Path，含传递依赖）
2. 对每个已解析的 Path Dependency：
     确定 Effective Source（考虑 Bender.local override）
     按第 2 章计算 Content Revision
3. 用新 Revision 构造新的 Locked 结构
4. 原子写入 Root Bender.lock（内容无变化则跳过）
5. 默认执行 checkout（--no-checkout 可关闭）
```

强制要求：

- 处理全部已解析 Path Dependency，包括直接与传递依赖；
- 按 Effective Source 计算；
- 允许 Expected 与 Actual 不一致，并替换旧值；
- 不得修改子 Package 的 `Bender.lock`；
- 不得为计算 Revision 执行子 Package 的 Update；
- 不得改变 Git Dependency 的版本解析策略；
- `frozen: true` 时拒绝更新；
- 遇到 Invalid/Unsupported Revision 时不得静默覆盖。

**选择性更新【待确认】**：`bender update <PACKAGE>` / `--new-only` / `--recursive` 时，
“处理全部 Path Dependency”与“不静默接受范围外变化”需要明确解释。
建议：范围内重新计算并更新；范围外重新计算用于校验，Mismatch 报错并提示全量 update。
见 [08-risks](./08-risks.md) Q3。

> 写 Lock 发生在 checkout 之前（与现有实现一致）；checkout 失败不自动回滚 Lockfile，见 Q4。

## 4.4 `bender checkout`

Git Dependency 保留现有行为。Path Dependency：

```text
actual = calculate_content_revision(package)
if actual != expected:
    return RevisionMismatch
```

不得：

- 修改 Path Dependency 文件内容；
- 自动执行 Git Checkout；
- 自动接受新 Revision；
- 自动修改 `Bender.lock`；
- 自动更新子 Package 的 Lockfile。

失败返回非零退出码。

## 4.5 `bender sources` 与 `bender script`

这两个命令直接产出综合/仿真输入，必须在输出前完成需要校验的 Path Dependency 校验。

```sh
bender script vivado -t synthesis > compile.tcl
```

Mismatch 时：

- 返回非零；
- stderr 包含原因；
- 不得向 stdout 写入看似有效的部分脚本。

当前 `sources` 与 `script` 都是先构造结果再写 stdout，把校验放在命令分发之前即可满足要求。

## 4.6 `bender path`

`bender path router` 对带 Content Revision 的 Path Dependency 必须先校验实际内容，再打印路径。
失败时不得输出可被调用者误认为有效目录的结果。当前实现是在 checkout 后一次性打印，校验放在打印前。

## 4.7 `bender snapshot`

Snapshot 是合法的 Lockfile 写入路径，语义见 [03-lockfile](./03-lockfile.md) 3.8：

- 接受 Path 当前内容时只更新 `revision`；
- 不改变 `source.Path`；
- 不把 Path 转成 Git；
- 不修改子 Package Lockfile；
- Path 的具体 CLI 接口需先分析现有 Snapshot 行为（Q2）。

## 4.8 `bender revision`

功能：计算 Root Package **自身**的 Content Revision。默认不解析、不校验依赖。

```sh
bender revision
# stdout: sha256-v1:<64 hex>
```

| 属性 | 要求 |
| :--- | :--- |
| Git 仓库 | 不要求存在 |
| `Bender.lock` | 不要求存在 |
| 依赖下载 | 不要求完成 |
| 网络访问 | 不允许 |
| 依赖解析 | 不允许 |
| 文件修改 | 不允许 |
| Target 参数 | 不影响 Revision |
| 标准输出 | 单行 Revision |
| 错误输出 | stderr |
| 成功/失败退出码 | 0 / 非零 |

即使 Root Package 在 Git 仓库中，也输出 Content Revision，而不是 Git Commit。

**重要语义**：若某个 Path Dependency 已修改但 Root Lockfile 未更新，Root Content Revision 保持不变。
这是预期行为（Lockfile 变化后 Root Revision 也会变化，见 Q5）。

### 4.8.1 `bender revision --verify`

等价于在同一次命令执行中完成：

```sh
bender verify --strict && bender revision
```

要求：

- Verification 失败时返回非零；
- 不输出正常 Revision 字符串；
- 不修改任何文件；
- 不执行 Update、不自动下载依赖；
- 成功时 stdout 仅包含 Root Content Revision；
- 复用 Manifest、Lockfile 和依赖检查结果；
- 两个命令都成功时，`revision` 与 `revision --verify` 输出必须完全相同；
- `--verify` 只增加验证前置条件，不改变 Revision 算法。

适合 CMake、CI、RTL 编译器和仿真加速工具：

```sh
RTL_REVISION=$(bender revision --verify)
```

Verified Revision 仍不是完整 Build Hash；Target、Defines、Parameters、工具版本和 Bender 之外的外部输入
仍需构建系统记录。

### 4.8.2 `bender revision --files`（SHOULD）

输出当前参与 Revision 计算的文件集合，使用与 Hash 协议相同的规范化路径和排序：

```text
Bender.lock
Bender.yml
include/defs.svh
rtl/arbiter.sv
rtl/router.sv
```

用于确认内容边界、排查 Revision 意外变化、检查 Include Directory 与嵌套 Package 排除规则。
不作为核心功能前置依赖。

### 4.8.3 `bender revision --json`（MAY）

未来可选输出：

```json
{
  "package": "router",
  "revision": "sha256-v1:...",
  "algorithm": "sha256",
  "protocol_version": 1,
  "file_count": 5,
  "lockfile_present": true
}
```

v1 不要求实现 SBOM/SPDX/CycloneDX 或完整 Build Provenance。

## 4.9 `bender verify`

验证 Root Package 的依赖是否与 Lockfile 一致，不修改任何内容。

基本要求：

- 必须存在 `Bender.lock`（缺失报错，且不生成）；
- 不自动 Update / Checkout；
- 校验所有带 Content Revision 的 Path Dependency；
- Git Dependency 检查实际 Checkout 与锁定 Revision 是否一致；
- 缺失 Checkout 报错，不自动下载；
- 不递归验证子 Package 自己的 Lockfile。

严格模式 `bender verify --strict` 额外要求：

- 全部有效 Path Dependency 已锁定（拒绝 `null`）；
- Path Revision 一致；
- Git Checkout 与锁定 Revision 一致；
- Git Dependency 不存在影响受管理内容的未提交修改；
- 当前 Effective Source 与锁定状态一致；
- 不存在缺失依赖。

推荐发布门禁：

```sh
bender verify --strict && bender revision
```

## 4.10 隐式 Update 与 Frozen

现有 Bender 在 Lockfile 不存在时会隐式 update。兼容策略：

- Lockfile 不存在：允许按原机制首次生成，且必须为 Path Dependency 记录 Content Revision；
- Lockfile 已存在且 Mismatch：不得把它当作自动 Update 的触发条件；
- 遵守 Frozen / Locked 限制；
- `revision`、`revision --verify`、`verify` 不允许隐式 Update。

> 当前 `cli.rs` 对除 `update`/`clean`/`fusesoc --single` 以及更早返回的 `init`/`completion` 外的命令，
> 在 Lockfile 缺失时都会调用 `update::run_plain`。`verify` 必须在进入该逻辑前拦截；
> `revision` 更早退出。

## 4.11 哪些命令执行校验

必须校验：`checkout`、`sources`、`script`、`path`、`pickle`、`verify`、`revision --verify`。
其中 `pickle` 不在原规范表内，但它同样产出供下游使用的源文件，建议纳入。

不自动校验：`packages`、`config`、`parents`、`audit`、`vendor`、`clone`、`snapshot`、`update`、`clean`。
`snapshot` 是接受变化的流程，不能因为旧内容不匹配而失败。

校验应在**依赖访问或命令输出之前的统一阶段**执行，不得分散到每个文件读取操作；
同时必须确保新增的依赖访问路径不会绕过校验。具体接入点见 [05-implementation](./05-implementation.md)。

## 4.12 诊断

### 4.12.1 Mismatch

```text
Error [CONTENT_REVISION_MISMATCH]:
  Path dependency content does not match the lockfile.

  Package:   router
  Path:      ip/router
  Expected:  sha256-v1:8f21c9...
  Actual:    sha256-v1:6a38e2...
  Lockfile:  /project/SoC/Bender.lock

To accept the current dependency content,
run 'bender update'.
```

必须包含：Package 名、实际路径、Expected、Actual、用于校验的 Root Lockfile、修复建议。
Frozen 模式下提示先按现有 Frozen 工作流解除/更新锁定。

### 4.12.2 Legacy / Source 不一致

```text
# Legacy Unlocked，普通模式
Warning: path dependency 'router' has no locked content revision.
Run 'bender update' to lock its current content.

# Legacy Unlocked，严格模式
Error: path dependency 'router' is not content-locked.

# SourceMismatch，普通模式
Warning: dependency 'router' is locked as Git but currently resolves to a Path source.
Strict verification will reject this state.
```

### 4.12.3 错误分类

| 错误类型 | 触发条件 |
| :--- | :--- |
| `ManifestNotFound` | Package 缺少有效 Manifest |
| `ManifestParseError` | Manifest 无法解析 |
| `SourceFileNotFound` | 已声明源文件不存在 |
| `IncludeDirNotFound` | 已声明 Include Directory 不存在 |
| `SourceReadError` | 文件不可读 |
| `PathOutsidePackage` | 文件位于 Package 边界之外 |
| `InvalidPathEncoding` | 路径无法按协议编码 |
| `UnsupportedFileType` | 文件类型不受支持 |
| `SymlinkNotSupported` | 受管理路径包含符号链接 |
| `OverlappingPackageContent` | 输入违反 Package 内容归属边界 |
| `InvalidRevisionFormat` | Revision 格式非法 |
| `UnsupportedRevisionFormat` | Revision 协议不受支持 |
| `RevisionMismatch` | Expected 与 Actual 不一致 |
| `UnlockedPathDependency` | 严格模式下依赖未锁定 |
| `DependencyCycle` | 依赖图存在循环 |
| `ConcurrentModification` | Hash 期间文件被修改 |
| `LockfileWriteError` | 无法安全写入 Lockfile |

任何无法完整计算 Revision 的情况都必须返回错误；不得跳过不可读文件，
不得用空 Hash 或 `unknown` 代替有效 Revision。

当前诊断体系在 `src/diagnostic.rs`：`Warnings` 已有 `W01`–`W18`。
建议新增 Legacy Unlocked 警告（如 `W19`），并为 Content Revision 错误使用稳定的 `miette` code。
