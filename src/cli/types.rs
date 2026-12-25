use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "patch-ts",
    about = "Tree-sitter-aware patching tool for LLM agents"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Boxed: `PatchArgs` is by far the largest variant.
    Patch(Box<PatchArgs>),
    Balance(BalanceArgs),
    Explain(ExplainArgs),
    Fix(FixArgs),
    Git(GitArgs),
    SemDiff(SemDiffArgs),
    Provenance(ProvenanceQueryArgs),
    Gate(GateArgs),
    Score(ScoreArgs),
    Index(IndexArgs),
    Evolve(EvolveArgs),
    Review(ReviewArgs),
    Attest(AttestArgs),
    GenerateTests(GenerateTestsArgs),
    Verify(VerifyArgs),
    TraceVerify(TraceArgs),
    Watch(WatchArgs),
    Impact(ImpactArgs),
    Entity(EntityArgs),
    Key(KeyArgs),
    Heal(HealArgs),
    Recall(RecallArgs),
    Context(ContextArgs),
    Mcp,
    McpHttp(McpHttpArgs),
    McpGateway(McpGatewayArgs),
    Undo,
    Redo,
    History,
    Lsp,
    AdaptThreshold,
    AdaptStrategy,
}

#[derive(Parser, Debug)]
pub struct AttestArgs {
    #[arg(long)]
    pub since: String,
    #[arg(long)]
    pub output: Option<String>,
    #[arg(long)]
    pub json: bool,
    #[arg(long)]
    pub cra_report: bool,
}

#[derive(Parser, Debug)]
pub struct McpGatewayArgs {
    #[arg(long, default_value = "9090")]
    pub port: u16,
    #[arg(long, default_value = "policy.toml")]
    pub policy: String,
    #[arg(long)]
    pub auth_token: Option<String>,
}

#[derive(Parser, Debug)]
pub struct GenerateTestsArgs {
    #[arg(short, long)]
    pub file: String,
    #[arg(long)]
    pub old: String,
    #[arg(long)]
    pub new: String,
    #[arg(long)]
    pub output: Option<String>,
    #[arg(long)]
    pub json: bool,
}

#[derive(Parser, Debug)]
pub struct VerifyArgs {
    #[arg(short, long)]
    pub file: String,
    #[arg(long)]
    pub json: bool,
}

/// Colour and word-highlight toggles for commands that print the visual diff
/// view (docs/patch-ts-v1.11.0.md §4.1, §4.2, §6.1).
#[derive(clap::Args, Debug, Clone)]
pub struct VisualToggles {
    /// Syntect theme for the diff view (§4.1): `dark`, `light`,
    /// `deuteranopia`, `highcontrast`.
    #[arg(long, default_value = "dark")]
    pub theme: Option<String>,
    /// Disable all colour output (§6.1); also honours `NO_COLOR`/`CLICOLOR=0`.
    #[arg(long)]
    pub no_color: bool,
    /// Disable word-level token highlights in the diff view (§4.2).
    #[arg(long)]
    pub no_word_diff: bool,
}

/// Markdown report toggle for commands that can emit PR-ready documents
/// (docs/patch-ts-v1.11.0.md §4.4).
#[derive(clap::Args, Debug, Clone)]
pub struct ReportToggles {
    /// Render the report as a Markdown document instead of the terminal view.
    #[arg(long)]
    pub markdown: bool,
}

/// Colour master switch for commands that colourise their terminal output
/// (docs/patch-ts-v1.11.0.md §4.1, §6.1).
#[derive(clap::Args, Debug, Clone)]
pub struct ColourToggle {
    /// Disable all colour output (§6.1); also honours `NO_COLOR`/`CLICOLOR=0`.
    #[arg(long)]
    pub no_color: bool,
}

#[derive(Parser, Debug)]
pub struct ReviewArgs {
    #[arg(short, long)]
    pub file: String,
    #[arg(long)]
    pub old: String,
    #[arg(long)]
    pub new: String,
    #[arg(long)]
    pub tui: bool,
    #[arg(long)]
    pub dashboard: bool,
    #[arg(long)]
    pub json: bool,
    /// Terminal report format toggle.
    #[command(flatten)]
    pub report: ReportToggles,
    /// Diff-view colour, theme and word-highlight controls.
    #[command(flatten)]
    pub visual: VisualToggles,
}

#[derive(Parser, Debug)]
pub struct EvolveArgs {
    #[arg(short, long)]
    pub file: String,
    #[arg(long)]
    pub old: String,
    #[arg(long)]
    pub new: String,
    #[arg(long, default_value = "10")]
    pub population_size: usize,
    #[arg(long, default_value = "30")]
    pub evolve_timeout: u64,
    #[arg(long)]
    pub apply: bool,
    #[arg(long)]
    pub json: bool,
}

#[derive(Parser, Debug)]
pub struct IndexArgs {
    #[arg(long)]
    pub callers: Option<String>,
    #[arg(long)]
    pub rebuild: bool,
    #[arg(long)]
    pub json: bool,
}

#[derive(Parser, Debug)]
pub struct ScoreArgs {
    #[arg(short, long)]
    pub file: String,
    #[arg(long)]
    pub old: String,
    #[arg(long)]
    pub new: String,
    #[arg(long)]
    pub confidence: Option<f64>,
    #[arg(long)]
    pub uniqueness_score: Option<f64>,
    #[arg(long)]
    pub cross_file_impact: Option<usize>,
    #[arg(long)]
    pub json: bool,
    /// Render the scorecard as a Markdown table (docs/patch-ts-v1.11.0.md
    /// §4.4) with plain-text bars instead of ANSI colour.
    #[arg(long)]
    pub markdown: bool,
    /// Disable all colour output (§6.1); also honours `NO_COLOR`/`CLICOLOR=0`.
    #[arg(long)]
    pub no_color: bool,
}

#[derive(Parser, Debug)]
pub struct GateArgs {
    #[arg(long, default_value = "syntax,compile")]
    pub stages: String,
    #[arg(short, long)]
    pub file: String,
    /// Pre-patch content for content-comparing stages such as `cross_file`
    /// (defaults to the file's current content).
    #[arg(long)]
    pub old: Option<String>,
    /// Post-patch content for content-comparing stages (defaults to the
    /// file's current content).
    #[arg(long)]
    pub new: Option<String>,
    #[arg(long)]
    pub json: bool,
    #[arg(long, default_value = "30")]
    pub compile_timeout: u64,
    #[arg(long)]
    pub parallel: bool,
    #[arg(long)]
    pub lsp_command: Option<String>,
    #[arg(long)]
    pub lsp_args: Option<String>,
    /// Terminal report format toggle.
    #[command(flatten)]
    pub report: ReportToggles,
    /// Colour master switch.
    #[command(flatten)]
    pub colour: ColourToggle,
    /// Number of adversarial corruption cases for the `adversarial` stage
    /// (docs/patch-ts-v1.15.0.md §4.2; default 5).
    #[arg(long)]
    pub adversarial_iterations: Option<usize>,
}

#[derive(Parser, Debug)]
pub struct GitArgs {
    #[command(subcommand)]
    pub action: GitAction,
}

#[derive(Subcommand, Debug)]
pub enum GitAction {
    Apply(GitApplyArgs),
    Diff(GitDiffArgs),
}

/// Execution toggles shared by patch-flavoured subcommands.
#[derive(clap::Args, Debug, Default)]
pub struct RunToggles {
    #[arg(long)]
    pub dry_run: bool,
    #[arg(long)]
    pub force: bool,
    #[arg(long)]
    pub no_backup: bool,
}

/// Extra git-diff toggles.
#[derive(clap::Args, Debug, Default)]
pub struct GitDiffToggles {
    #[arg(long)]
    pub dry_run: bool,
    #[arg(long)]
    pub force: bool,
    #[arg(long)]
    pub no_backup: bool,
}

/// Recall output toggles.
#[derive(clap::Args, Debug, Default)]
pub struct RecallToggles {
    #[arg(long)]
    pub prompt: bool,
    #[arg(long)]
    pub entropy: bool,
    #[arg(long)]
    pub pre_fetch: bool,
}

/// Balance flow toggles.
#[derive(clap::Args, Debug, Default)]
pub struct BalanceToggles {
    #[arg(long)]
    pub serial: bool,
    #[arg(long)]
    pub allow_all_paths: bool,
}

#[derive(Parser, Debug)]
pub struct GitApplyArgs {
    pub commit: String,
    #[arg(long)]
    pub file: Option<String>,
    #[arg(long, default_value = "5")]
    pub fuzz: usize,
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub toggles: RunToggles,
}

#[derive(Parser, Debug)]
pub struct GitDiffArgs {
    pub target: String,
    #[arg(long)]
    pub file: Option<String>,
    #[arg(long)]
    pub apply: bool,
    #[arg(long, default_value = "5")]
    pub fuzz: usize,
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub toggles: GitDiffToggles,
}

#[derive(Parser, Debug)]
pub struct SemDiffArgs {
    #[arg(long)]
    pub file: Option<String>,
    #[arg(long)]
    pub old: String,
    #[arg(long)]
    pub new: String,
    #[arg(long)]
    pub json: bool,
    #[arg(long)]
    pub tui: bool,
}

#[derive(Parser, Debug)]
pub struct ProvenanceQueryArgs {
    #[arg(long)]
    pub since: Option<String>,
    #[arg(long)]
    pub file: Option<String>,
    #[arg(long)]
    pub output: Option<String>,
    #[arg(long)]
    pub json: bool,
}

#[derive(Parser, Debug)]
pub struct TraceArgs {
    #[arg(long)]
    pub since: Option<String>,
    #[arg(long)]
    pub key: Option<String>,
    #[arg(long)]
    pub json: bool,
}

#[derive(Parser, Debug)]
pub struct McpHttpArgs {
    #[arg(long, default_value = "9090")]
    pub port: u16,
    #[arg(long, default_value = "127.0.0.1")]
    pub bind: String,
    #[arg(long)]
    pub auth_token: Option<String>,
}

#[derive(Parser, Debug)]
pub struct ImpactArgs {
    #[arg(long)]
    pub symbol: String,
    #[arg(long)]
    pub recursive: bool,
    #[arg(long)]
    pub json: bool,
    /// Disable all colour output (§6.1); also honours `NO_COLOR`/`CLICOLOR=0`.
    #[arg(long)]
    pub no_color: bool,
}

#[derive(Parser, Debug)]
pub struct EntityArgs {
    #[command(subcommand)]
    pub action: EntityAction,
}

#[derive(Subcommand, Debug)]
pub enum EntityAction {
    List {
        #[arg(short, long)]
        file: String,
        #[arg(long)]
        json: bool,
    },
    Show {
        #[arg(long)]
        symbol: String,
        #[arg(short, long)]
        file: String,
    },
    Replace {
        #[arg(long)]
        symbol: String,
        #[arg(short, long)]
        file: String,
        #[arg(long)]
        new: String,
    },
    Body {
        #[arg(long)]
        symbol: String,
        #[arg(short, long)]
        file: String,
        #[arg(long)]
        new: String,
    },
}

#[derive(Parser, Debug)]
pub struct KeyArgs {
    #[command(subcommand)]
    pub action: KeyAction,
}

#[derive(Subcommand, Debug)]
pub enum KeyAction {
    Generate {
        #[arg(long, default_value = "keypair.json")]
        output: String,
    },
    Rotate {
        #[arg(long)]
        key: Option<String>,
    },
}

#[derive(Parser, Debug)]
pub struct HealArgs {
    #[arg(short, long)]
    pub file: String,
    #[arg(long)]
    pub apply: bool,
    #[arg(long, default_value = "10")]
    pub max_cost: usize,
    #[arg(long, default_value = "language-aware")]
    pub heuristic: String,
    #[arg(long)]
    pub json: bool,
}

#[derive(Parser, Debug)]
pub struct RecallArgs {
    #[arg(short, long)]
    pub file: String,
    #[arg(short, long)]
    pub line: usize,
    #[arg(long)]
    pub old: String,
    #[arg(long)]
    pub new: String,
    #[arg(long)]
    pub error_code: String,
    #[arg(long)]
    pub error_message: Option<String>,
    #[arg(long, default_value = "5")]
    pub context_lines: usize,
    #[arg(long)]
    pub json: bool,
    #[arg(long, default_value = "2.5")]
    pub entropy_threshold: f64,
    #[arg(long)]
    pub minimal: bool,
    #[command(flatten)]
    pub toggles: RecallToggles,
    #[arg(long)]
    pub session: Option<String>,
    #[arg(long)]
    pub max_tokens: Option<usize>,
}

/// Arguments for `patch-ts context`: minimal, high-value agent context.
#[derive(Parser, Debug)]
pub struct ContextArgs {
    #[arg(short, long)]
    pub file: String,
    /// 1-based anchor line; omit when `--symbol` anchors instead.
    #[arg(short, long)]
    pub line: Option<usize>,
    /// Anchor by entity name instead of a line.
    #[arg(long)]
    pub symbol: Option<String>,
    /// Hard cap on emitted tokens (chars/4 estimate, like `recall`).
    #[arg(long)]
    pub max_tokens: Option<usize>,
    #[arg(long)]
    pub json: bool,
}

// `PatchArgs` deliberately mirrors the CLI surface of the `patch` subcommand,
// which exposes ~20 independent boolean flags. Fragmenting them into artificial
// nested groups would obscure the help output and the 1:1 flag mapping, so the
// `struct_excessive_bools` lint is consciously exempted for this clap mirror.
#[allow(clippy::struct_excessive_bools)]
#[derive(Parser, Debug, Clone)]
pub struct PatchArgs {
    #[arg(short, long, required_unless_present = "files")]
    pub file: Option<String>,
    #[arg(long, conflicts_with = "file")]
    pub files: Option<String>,
    #[arg(short, long)]
    pub line: Option<usize>,
    #[arg(short = 'z', long, default_value = "5")]
    pub fuzz: usize,
    #[arg(long)]
    pub old: Option<String>,
    #[arg(long)]
    pub new: Option<String>,
    #[arg(long, default_value = "0.9")]
    pub confidence: f64,
    #[arg(long)]
    pub fix_indent: bool,
    #[arg(long, conflicts_with = "line")]
    pub diff: bool,
    #[arg(long)]
    pub fix_headers: bool,
    #[arg(long, conflicts_with_all = ["line","diff"])]
    pub delete: Option<usize>,
    #[arg(long, requires = "delete")]
    pub expect: Option<String>,
    #[arg(long, conflicts_with_all = ["line","diff","delete"])]
    pub after: Option<usize>,
    #[arg(long, requires = "after")]
    pub content: Option<String>,
    #[arg(long)]
    pub dry_run: bool,
    #[arg(long)]
    pub force: bool,
    #[arg(long)]
    pub no_backup: bool,
    #[arg(long)]
    pub json: bool,
    #[arg(long)]
    pub no_auto_repair: bool,
    #[arg(long, conflicts_with = "line")]
    pub marker: Option<String>,
    #[arg(long)]
    pub serial: bool,
    /// Preview the proposed diff in the interactive TUI before anything is
    /// written (docs/patch-ts-v1.2.0.md BRS UC-1). The file is only modified
    /// after the patch is accepted in the TUI.
    #[arg(long)]
    pub tui: bool,
    #[arg(long)]
    pub plugin: Option<String>,
    #[arg(long)]
    pub allow_all_paths: bool,
    #[arg(long, conflicts_with_all = ["line","diff","delete","after","marker"])]
    pub symbol: Option<String>,
    #[arg(long, conflicts_with_all = ["line","diff","delete","after","marker"])]
    pub url: Option<String>,
    #[arg(long, conflicts_with_all = ["line","diff","delete","after","marker"])]
    pub git_commit: Option<String>,
    #[arg(long)]
    pub no_strip_fence: bool,
    #[arg(long)]
    pub no_compile_check: bool,
    #[arg(long, default_value = "30")]
    pub compile_timeout: u64,
    #[arg(long)]
    pub no_sanitize: bool,
    #[arg(long)]
    pub no_ellipsis: bool,
    #[arg(long, default_value = "0.2")]
    pub uniqueness_weight: f64,
    #[arg(long)]
    pub strict_whitespace: bool,
    #[arg(long)]
    pub cross_file: bool,
    #[arg(long)]
    pub agent: Option<String>,
    #[arg(long)]
    pub model: Option<String>,
    #[arg(long)]
    pub no_provenance: bool,
    #[arg(long)]
    pub validate_first: bool,
    #[arg(long)]
    pub verify: bool,
    #[arg(long)]
    pub verify_test: Option<String>,
    #[arg(long, requires = "symbol")]
    pub entity_body: bool,

    #[arg(long)]
    pub preserve_comments: bool,

    #[arg(long, requires = "preserve_comments")]
    pub preserve_orphan_comments: bool,

    /// Diff-view colour, theme and word-highlight controls
    /// (docs/patch-ts-v1.11.0.md §4.1, §4.2, §6.1).
    #[command(flatten)]
    pub visual: VisualToggles,
}

#[derive(Parser, Debug)]
pub struct BalanceArgs {
    #[arg(short, long, required_unless_present = "files")]
    pub file: Option<String>,
    #[arg(long, conflicts_with = "file")]
    pub files: Option<String>,
    #[arg(long)]
    pub function: Option<String>,
    #[arg(long)]
    pub apply: bool,
    #[arg(long, default_value = "10")]
    pub max_cost: usize,
    #[arg(long)]
    pub json: bool,
    #[arg(long)]
    pub plugin: Option<String>,
    #[command(flatten)]
    pub toggles: BalanceToggles,
}

#[derive(Parser, Debug)]
pub struct FixArgs {
    #[arg(long)]
    pub error_file: Option<String>,
    #[arg(long)]
    pub apply: bool,
    #[arg(long)]
    pub force: bool,
    #[arg(long)]
    pub file: Option<String>,
    #[arg(long)]
    pub json: bool,
}

#[derive(Parser, Debug)]
pub struct WatchArgs {
    #[arg(short, long)]
    pub path: String,
    #[arg(long, default_value = "500")]
    pub delay: u64,
    #[arg(long)]
    pub ignore: Option<Vec<String>>,
    #[arg(long)]
    pub hooks: Option<String>,
}

#[derive(Parser, Debug)]
pub struct ExplainArgs {
    #[arg(short, long)]
    pub file: String,
    #[arg(short, long)]
    pub line: usize,
    #[arg(long)]
    pub json: bool,
    #[arg(long, default_value = "dark")]
    pub theme: Option<String>,
    /// Disable all colour output (§6.1); also honours `NO_COLOR`/`CLICOLOR=0`.
    #[arg(long)]
    pub no_color: bool,
}
