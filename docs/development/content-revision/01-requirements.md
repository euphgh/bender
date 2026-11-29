# 1. 需求说明

## 1.1 背景

Bender 用 `Bender.yml` 描述 Package，用 `Bender.lock` 记录依赖解析结果。
Git Dependency 用 Git Commit 作为 `revision`；Path Dependency 的锁定项通常是：

```yaml
packages:
  router:
    revision: null
    version: null
    source:
      Path: ip/router
```

本地目录可以直接用，但无法判断内容在锁定后是否变化。由此导致：

- 无法验证 Path Dependency 是否符合 Lockfile 记录的设计状态；
- 无法为不使用 Git 的 Package 提供稳定版本标识；
- 相同的 `Bender.lock` 可能对应不同的实际 RTL 内容；
- 下游综合、仿真、仿真加速和软件编译工具无法可靠追踪 RTL 版本。

## 1.2 目标

对 Path Dependency，Bender 必须能够：

1. 计算 Content Revision；
2. 写入现有 `Bender.lock` 的 `revision` 字段；
3. 在使用时重新计算 Actual Revision；
4. 与 Expected Revision 比较；
5. 不匹配时拒绝继续使用（非零退出码）；
6. 允许用户通过显式 Update 或 Snapshot 在各自授权范围内接受新 Revision。

对 Root Package，必须提供独立、只读、离线的 Content Revision 查询接口，
并可选地与依赖校验组合为 Verified Revision。

**优先级**：先满足内部工程的严格版本管理需求，再考虑上游合并。
不得为了潜在的上游接受度牺牲内部需求；但实现必须保留未来 Opt-in 策略的扩展边界。

Content Revision 标识 Bender Package 自身管理的内容，而非 Git 跟踪的文件树。直接声明、glob 与 Bender 支持的 external filelist 声明具有一致的内容覆盖原则；具体输入边界见 [02-specification](./02-specification.md) §2.3–2.5。不同声明形式不要求产生相同 Hash。

## 1.3 非目标

- 创建 Git 仓库或模拟 Commit 历史；
- 保存历史源码快照、自动恢复历史 Revision；
- 实现 Content-Addressable Storage；
- 新的依赖版本解析算法；
- 替代 Git Dependency 管理；
- 计算 Target/工具链相关的 Build Hash；
- 无条件 Hash 整个 Package Root；
- 自动更新子 Package 的 `Bender.lock`；
- 当前版本实现 SBOM/SPDX/CycloneDX 或完整 Build Provenance；
- 当前版本实现 Package/Dependency/CLI 级别的 Opt-in 锁定配置。

Content Revision 是**内容身份与完整性校验**机制，不是版本控制系统。

完整的依赖更新事务及 Checkout 自动回滚不属于本功能；Lockfile 原子写入和写入前校验仍为强制要求。

## 1.4 术语

| 术语 | 定义 |
| :--- | :--- |
| Package | 由 `Bender.yml` 定义的源代码管理单元，有独立 Package Root |
| Root Package | 当前命令操作的顶层 Package |
| Git Revision | Git Commit 标识；现有机制不变 |
| Content Revision | Package 自身受管理内容的确定性 SHA-256 |
| Expected Revision | Root Lockfile 中记录的 Revision |
| Actual Revision | 按依赖当前实际内容计算的 Revision |
| Revision Match / Mismatch | Expected 与 Actual 一致 / 不一致 |
| Declared Source | Manifest 中声明的依赖来源 |
| Locked Source | `Bender.lock` 中记录的依赖来源 |
| Effective Source | 当前命令实际使用的依赖来源（可能被 `Bender.local` 覆盖） |

**Revision 类型由 Source 类型决定**，不由目录是否在 Git 仓库中决定：

| Source 类型 | 存在 Git 仓库 | Revision 类型 |
| :--- | :--- | :--- |
| Git | 是 | Git Revision |
| Path | 是 | Content Revision |
| Path | 否 | Content Revision |

Path Dependency 即使在 Git 仓库中，也必须计算 Content Revision，不得使用 Git HEAD 代替。

## 1.5 典型场景

**首次锁定**：`soc` 的 Manifest 声明 `router: { path: ip/router }`。
`bender update` 解析依赖树，计算 `router` 的 Content Revision，写入 `soc/Bender.lock`。

**修改本地依赖**：修改 `ip/router/rtl/arbiter.sv` 后执行 `bender script vivado -t synthesis`。
Bender 报 Revision Mismatch，返回非零，不输出看似有效的脚本；执行 `bender update` 后才接受。

**构建产物追踪**：

```sh
bender revision --verify
```

成功时输出 Root Content Revision；失败时不输出 Revision。该值可写入构建产物，
但仍不是完整 Build Hash：Target、Defines、Parameters、工具版本和 Bender 之外的外部输入需由构建系统另行记录。

## 1.6 强制设计原则

| ID | 原则 | 规范 |
| :--- | :--- | :--- |
| DP-01 | Package Ownership | Revision 仅由 Package 自身管理的内容决定 |
| DP-02 | Lockfile Inclusion | 自身 `Bender.lock` 存在时必须参与 Hash |
| DP-03 | Parent Independence | 父 Package 的 Lockfile 不得参与子 Package 的 Hash |
| DP-04 | Read-only Calculation | Revision 计算不得修改任何文件 |
| DP-05 | Root-level Verification | 依赖校验以当前 Root Package 的 Lockfile 为准 |
| DP-06 | Acyclic Dependency | 不支持循环 Package 依赖 |
| DP-07 | Determinism | 相同有效输入必须产生相同 Revision |
| DP-08 | Explicit Acceptance | 只有显式 Update 或 Snapshot 在各自授权范围内才能接受新 Revision；Clone 仅可在其原有操作范围内显式解锁，不得隐式扩大范围 |
| DP-09 | Source Isolation | 不得隐式纳入其他 Package 的源文件 |
| DP-10 | Git Compatibility | 不改变现有 Git Dependency 的核心语义 |

## 1.7 核心决策（ADR）

| ID | 决策 |
| :--- | :--- |
| ADR-01 | 用 Content Revision 替代 Path Dependency 缺失的 Git Revision |
| ADR-02 | 不区分 Local Revision 与 Package Revision，统一为 Content Revision |
| ADR-03 | 自身 `Bender.lock` 存在时必须参与 Hash |
| ADR-04 | 不直接 Hash 依赖 Package 的源码 |
| ADR-05 | 父 Package 的 Lockfile 不参与子 Package Revision |
| ADR-06 | 复用 Lockfile 的 `revision` 字段 |
| ADR-07 | Path Dependency 只校验 Revision，不做历史 Checkout |
| ADR-08 | Revision 计算无文件修改副作用 |
| ADR-09 | 只有显式操作才能接受新 Revision |
| ADR-10 | 依赖校验以当前 Root Lockfile 为准 |
| ADR-11 | Revision 类型由有效 Source 类型决定 |
| ADR-12 | 不实现源码快照存储与历史恢复 |
| ADR-13 | Engine / Locking / Verification 解耦（v1.1） |
| ADR-14 | 默认锁定，不引入 Opt-in 配置；Clone 是显式开发态解锁例外（Q8） |
| ADR-15 | 外部 Revision 格式为 `sha256-v1:`（v1.1） |
| ADR-16 | 嵌套 Package 所有权由本地文件系统判定（v1.1） |

## 1.8 保持不变的核心设计

1. 统一使用 Content Revision，不区分 Local/Package Revision。
2. 自身 `Bender.yml` 必须参与 Hash。
3. 自身管理的全部源文件必须参与 Hash。
4. 所有 Target 下的源文件均参与 Hash。
5. 自身 `Bender.lock` 如果存在必须参与 Hash。
6. 不直接 Hash 依赖 Package 的源码。
7. 父 Lockfile 不进入子 Package Revision。
8. Revision 计算是只读操作。
9. Path Dependency 复用现有 `revision` 字段。
10. Path Dependency 不支持历史版本 Checkout。
11. Mismatch 不得被静默接受。
12. 不实现历史快照存储。
13. 第一版使用 SHA-256 和确定性二进制编码。
14. 依赖校验以 Root Lockfile 为准。

## 1.9 默认策略

当前版本采用**严格锁定**，不采用上游候选的 Opt-in 策略：

- 新增及授权更新范围内的有效 Path Dependency 必须有 Content Revision；范围外已有 Unlocked 保留并警告；仅 Clone 原有开发操作范围允许主动写入 `null`（§3.15），不得扩展为普通 Path 的解锁入口；
- 已锁定的 Path Dependency 在使用时必须校验；
- Mismatch 必须失败，不自动接受；
- `revision: null` 表示 Unlocked（可能来自旧 Lockfile 或 Clone 开发态），普通消费模式警告并允许，严格模式拒绝；授权 Update 重新锁定；不新增 Development 字段或区分来源；
- 不新增 `lock: true`、Package 级或 CLI 级启用开关。

实现不得把该策略耦合进 Engine；未来应能在不改变 Hash 协议的前提下增加
Package 级 Opt-in、Dependency 级 Opt-in 或 CLI 校验控制；当前仅保留 Clone 原有开发态例外。
