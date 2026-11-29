# D1–D3 用户手册整合验收记录

日期：2026-11-29。基线：`7bf7b4a0de035555d03366714987ff8f174add25`。
本次仅整合英文用户手册、迁移开发文档并补充文档验收证据；不修改功能、Hash Protocol、CLI 或测试预期，不宣告正式发布。

## 阶段与提交

| 阶段 | 提交 | 内容 |
| --- | --- | --- |
| D1 | `131f4ef2b0a97b59d992e2317586acf29efd8bb7` — `docs: integrate content revision concepts` | 新概念页及 Overview、Principles、Dependencies、Lockfile、Local、Sources、文件对比与索引整合 |
| D2 | `0540b5d50ce61b7181ad7d315444be1beef64048` — `docs: document content locking workflows` | 可执行教程、开发/CI/脚本流程、命令策略及链接修复 |
| D3 | `cff1a8bbfb61de1b1e426d2ef88006b5e8fba3be` — `docs: separate development and user documentation` | 完整迁移开发目录、保留证据、补充本验收记录 |

D1/D2 提交时开发文档仍在原位置。D3 使用 `git mv` 整体迁移；原有 16 个文件全部保留，其中 15 个（01–12、3 个历史验证 JSON）逐字节一致。README 只补充定位、入口及当前执行状态，原有规范/历史正文保留。原始文件 SHA-256 与迁移对照见 [baseline.json](./validation/2026-11-29/baseline.json) 和 [migration.json](./validation/2026-11-29/migration.json)。

## DOC 验收

| ID | 结果 | 实际检查与证据 |
| --- | --- | --- |
| DOC-01 | 通过 | 两个新页面均加入 SUMMARY 与对应概念/工作流索引；构建产物链接检查通过。原 SUMMARY 条目与顺序完整保留。 |
| DOC-02 | 通过 | 核对现有相关页面、CLI help、Engine/Lock/Verify、命令调度及 Update/Clone/Snapshot/Audit 源码；修正仅 Git 锁定、Path 恢复及无条件一致性承诺，Lockfile 示例使用实际 `Git`/`Path` 标签。 |
| DOC-03 | 通过 | 从空目录执行教程全部 8 个 shell 代码块；首次锁定成功；修改 router 后 script 非零且 stdout 为空；Root 普通 revision 不变；update router 后 checkout、strict verify、verified revision 成功；普通与 verified digest 一致。见 [tutorial.json](./validation/2026-11-29/tutorial.json)。 |
| DOC-04 | 通过 | 重跑现有 content_locking 27 项和 content_revision 32 项，全部通过；覆盖更新范围、Clone/Snapshot、只读、全 Target/Filelist 等边界。额外实际检查 verify/strict/verified revision 失败时文件字节和 mtime 不变。 |
| DOC-05 | 通过（文档/本地验证） | 明确固定 fork commit 构建及工具依赖；旧版安装器不得作为新门禁。实际运行 CI 核心 shell 序列成功；缺锁时在 checkout 前退出且未创建锁。两个 provenance 写入示例在 mismatch 时保留旧文件。50 个用户手册 YAML 代码块均由 PyYAML 成功解析。未运行远端 CI 服务。 |
| DOC-06 | 通过 | 原命令标题和非 Content Revision 功能说明保留；末尾重复流程拆回各命令，保留旧流程 anchor；CI 旧可用子标题 anchor 保留。Filelist/identity 详细规则归概念页。修复原 pickle→sources 和 scripts→command 的失效 anchor。 |
| DOC-07 | 通过 | 开发目录 16 个原文件完整迁移；历史 01–12 及 3 个 JSON 字节不变；全仓（含隐藏文件、排除 .git/target）搜索旧路径。仅原始任务书 12 的迁移指令保留旧目录字面量作为历史，不是待修链接或脚本引用。无外部历史 commit permalink 改写。 |
| DOC-08 | 通过 | mdBook 0.4.52 构建成功；检查 26 个生成 HTML、1389 个本地 href/src、193 个用户 Markdown 链接，缺失文件/anchor 为 0；开发文档以临时联合 mdBook 检查 42 个 HTML、2363 个本地链接，缺失文件/anchor 为 0；`git diff --check` 通过。见 [links.json](./validation/2026-11-29/links.json)。 |
| DOC-09 | 通过 | 相对基线的改动仅在用户/开发文档内；源码、Cargo、测试、CI 配置、Hash Protocol 原文无修改。Windows/macOS、正式冻结及发布门禁维持原状态。 |

## 实际执行环境与命令

Linux 本地环境，`rustc 1.99.1`，当前 fork `target/debug/bender`（版本显示 0.32.1，身份以仓库代码和二进制 SHA-256 为准）；二进制摘要记录在 tutorial.json。mdBook 0.4.52 安装在 `target/doc-tools`；PyYAML 6.0.4 安装在 `target/documentation-python`，只用于 YAML 示例语法检查。生成文件和工具均未提交到源码树。

```sh
CARGO_HOME="$PWD/target/cargo-home" CC=clang CXX=clang++ \
  cargo test --locked --test content_revision --test content_locking
# 27 + 32 = 59 passed; 0 failed, 0 ignored.

target/doc-tools/bin/mdbook build book \
  --dest-dir "$PWD/target/documentation-book"
python3 docs/development/content-revision/validation/2026-11-29/check_links.py
git diff --check
```

构建/测试原始日志保留在本地 `target/documentation-validation/`。本次测试复用现有测试，没有新增或修改功能测试。先前 workspace/MSRV/兼容/性能证据完整保存在 [11-integration-validation](./11-integration-validation.md)，本次不声称重跑所有 P4 门禁。

教程按页面 shell 代码块顺序在临时目录执行，预期失败单独断言；真实 stdout/stderr/退出码均归档。额外 CI、只读和产物保留检查见 [additional-checks.json](./validation/2026-11-29/additional-checks.json)。YAML 解析只证明语法可解析，CLI 示例另由实际运行和 help/源码核对；不等于远端 CI 配置已部署。

链接检查脚本解析生成 HTML 的 href/src 与目标 id/name，检查本地文件、资源及 anchor；同时检查用户 Markdown 相对文件目标。开发文档检查将用户/开发目录按原相对层级复制到 `target/development-doc-book/src`，为 Markdown 页面生成临时 SUMMARY（额外添加根级首页避免 mdBook 复制子目录首页导致相对链接偏移），构建到 `target/development-doc-html`，再向同一脚本传入该目录与独立 JSON 输出路径；结果保存为 `validation/2026-11-29/development-links.json`。临时书籍未提交。外部 HTTP 链接未做网络存活检查。没有把 mdBook 构建成功等同于链接检查成功，也没有把文档验证等同于 EDA 编译/仿真成功。

## 阅读与评审

依据 [01](./01-requirements.md)、[02](./02-specification.md)、[03](./03-lockfile.md)、[04](./04-cli.md)、[11](./11-integration-validation.md)、[12](./12-documentation-plan.md)，结合 `src/cli.rs`、`src/content_revision/`、`src/cmd/{update,clone,snapshot,revision,verify,audit}.rs` 和相关集成测试核对。

通过 doc-coauthoring 的独立读者检查复核教程、identity/locking/verify 区别及 CI 失败处理。发现并修正文档草稿中的两个问题：

1. Snapshot 的目标内容检查只针对受影响 Path 子依赖，不是对所有 Git 目标的额外完整性保证；源码与规范一致，已收窄文档表述。
2. CI 构建前置条件补齐 Rust ≥1.89.0、CMake ≥3.24、clang/clang++ C++20 支持。

本次核对未发现新的、已确认的实现与规范不一致项，因此没有擅自修改实现或设计，也没有建立虚构的设计评审问题。

## 尚未解决与未执行

- Windows/macOS 实机或 CI 验证仍待确认；Linux 文档验收不替代跨平台门禁。
- Hash Protocol 正式冻结及正式发布仍待确认；此功能为当前 fork 能力，不能根据上游相同版本号推断支持。
- 远端 GitHub Actions/GitLab pipeline、用户实际私有 fork URL 与依赖供应步骤未部署执行。CI 文档明确这些是用户环境前置条件；核心验证序列已在本地运行。
- 外部链接存活与实际 EDA 编译/仿真不属于本次文档验收结果。
