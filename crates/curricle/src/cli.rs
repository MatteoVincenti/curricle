//! The commands. `docs/cli-contract.md` is their contract.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, CommandFactory as _, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use curricle_core::model::{ContactField, ReviewDepth, SourceKind};
use curricle_core::print::Template;
use curricle_core::tasks::PROTOCOL;
use curricle_text::Lang;
use serde_json::json;

use crate::folder::Choice;
use crate::install::{self, Agent};
use crate::out::{Exit, Failure, Out, Result};
use crate::person::{self, Changes};
use crate::steps::{self, Wish};
use crate::workspace::{FOLDER, Workspace};
use crate::{files, import, inspect, package};

/// Local, evidence-first resume engine. It guides the AI agent you already use, checks its answers and makes the files.
///
/// Curricle never calls a model. Commands marked [agent] open a task that an AI agent carries out.
#[derive(Debug, Parser)]
#[command(name = "curricle", version, max_term_width = 100)]
struct Cli {
    /// Folder that holds the workspace, instead of the closest one.
    #[arg(long, short = 'C', global = true, env = "CURRICLE_WORKSPACE", value_name = "FOLDER")]
    workspace: Option<PathBuf>,
    /// Print JSON.
    #[arg(long, global = true)]
    json: bool,
    /// Only results and errors.
    #[arg(long, short, global = true)]
    quiet: bool,
    /// More detail, on stderr.
    #[arg(long, short, global = true, conflicts_with = "quiet")]
    verbose: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Language {
    En,
    It,
}

impl From<Language> for Lang {
    fn from(l: Language) -> Self {
        match l {
            Language::En => Lang::En,
            Language::It => Lang::It,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Look {
    Classic,
    Technical,
    Executive,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Depth {
    /// The evidence reading alone.
    Quick,
    /// Evidence, recruiter, hiring manager, editor.
    Standard,
    /// All fourteen readings.
    Full,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Contact {
    Email,
    Phone,
    Link,
}

#[derive(Debug, Args)]
struct Deletion {
    /// Do not ask: the person already agreed.
    #[arg(long)]
    yes: bool,
    /// Show what would go, and stop.
    #[arg(long)]
    dry_run: bool,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Create a private workspace in this folder.
    Init {
        /// Folder for the workspace: this one, or the one of `--workspace`.
        folder: Option<PathBuf>,
        /// Language in which the person is spoken to.
        #[arg(long, value_enum, default_value = "en")]
        lang: Language,
    },
    /// Print the next step.
    Next {
        /// Protocol that the caller speaks.
        #[arg(long, default_value_t = PROTOCOL)]
        protocol: u32,
    },
    /// Check and store the answer to a task, then print the next step.
    Submit {
        /// Identifier of the task, such as t7.
        task: String,
        /// Read the answer from here instead of the task folder.
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Handle the open task.
    #[command(subcommand)]
    Task(TaskCommand),
    /// [person] Answer or decide in this terminal, without the agent.
    Approve,

    /// Import documents, public pages or writing samples.
    Ingest {
        /// Files, folders, https addresses, or - for text on stdin.
        #[arg(required_unless_present = "done")]
        targets: Vec<String>,
        /// Texts that show how the person writes. They prove nothing.
        #[arg(long)]
        voice: bool,
        /// Written by someone else about the person.
        #[arg(long, conflicts_with = "voice")]
        third_party: bool,
        /// The file holds text that the person pasted in the chat.
        #[arg(long)]
        pasted: bool,
        /// Read the subfolders of a folder too.
        #[arg(long)]
        recursive: bool,
        /// Leave out a file or a folder of this name. It can repeat.
        #[arg(long, value_name = "NAME")]
        exclude: Vec<String>,
        /// There are no more documents.
        #[arg(long, conflicts_with_all = ["targets", "voice", "third_party", "pasted", "recursive", "exclude"])]
        done: bool,
        /// Read and report, without storing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Print a document as clean text, the way Curricle stores it.
    Normalize { target: String },
    /// [agent] Read a source again.
    Extract {
        /// Identifier of the source, such as s1.
        source: String,
    },
    /// [agent] Questions about the career, without a posting.
    Discover,
    /// Print what is known.
    Profile,
    /// Trace a fact, an entry or the whole resume back to its sources.
    Evidence {
        /// f3 or e1; the current resume without it.
        id: Option<String>,
    },
    /// Contacts to print.
    #[command(subcommand)]
    Identity(IdentityCommand),
    /// [agent] Another round of questions about the open application.
    Interview,
    /// Print the approved voice, or define it.
    Voice {
        /// [agent] Define it from the beginning.
        #[arg(long)]
        again: bool,
    },
    /// Language, reviews, strict mode and personal writing rules.
    Config {
        #[arg(long, value_enum)]
        lang: Option<Language>,
        #[arg(long, value_enum)]
        reviews: Option<Depth>,
        /// Accept approvals only from `curricle approve` in a terminal.
        #[arg(long, value_name = "true|false")]
        strict: Option<bool>,
        /// A word that must never appear.
        #[arg(long, value_name = "WORD")]
        forbid: Vec<String>,
        /// A phrase that no rule reports.
        #[arg(long, value_name = "PHRASE")]
        allow: Vec<String>,
        /// Switch off a rule by name.
        #[arg(long, value_name = "RULE")]
        disable: Vec<String>,
        /// Switch it on again.
        #[arg(long, value_name = "RULE")]
        enable: Vec<String>,
    },

    /// Postings and applications.
    #[command(subcommand)]
    Job(JobCommand),
    /// [agent] Read the posting again.
    Analyze,
    /// Print how the approved facts answer the posting.
    Match {
        /// [agent] Compare again.
        #[arg(long)]
        again: bool,
    },
    /// Print what the posting asks and the facts do not show.
    Gaps,

    /// [agent] Write a version of the resume.
    #[command(visible_alias = "tailor")]
    Compose {
        /// balanced, technical, leadership, impact, concise, complete or transition.
        #[arg(long)]
        variant: Option<String>,
        /// Write it again from the facts.
        #[arg(long)]
        again: bool,
    },
    /// [agent] Rewrite lines, following a request or the open findings.
    #[command(visible_aliases = ["humanize", "optimize"])]
    Refine {
        /// What the person wants, in their words.
        request: Vec<String>,
    },
    /// Editorial findings on the resume, or on any file.
    Lint {
        file: Option<String>,
        #[arg(long, value_enum)]
        lang: Option<Language>,
    },
    /// [agent] A separate reading of the resume.
    Critique {
        #[arg(long, default_value = "recruiter")]
        role: String,
    },
    /// [agent] A reading that looks for the weakest claims.
    Challenge,
    /// [agent] Choose template, paper and length again.
    Layout,
    /// Print the approved resume as PDF and DOCX, and read both back.
    Render {
        /// Print the current text in every template, without approvals.
        #[arg(long)]
        preview: bool,
        /// Only this template, with --preview.
        #[arg(long, value_enum, requires = "preview")]
        template: Option<Look>,
    },
    /// Report of the checks on the files, or what parsers read in any PDF or DOCX.
    Ats { file: Option<String> },
    /// Compare the versions of the resume.
    Compare,
    /// Check that every quote, approval and file still holds.
    Validate,
    /// The last control before the package.
    Audit,
    /// Write the application package. Nothing is ever sent.
    #[command(visible_alias = "apply")]
    Export {
        /// Folder of the package.
        #[arg(long, value_name = "FOLDER")]
        to: Option<PathBuf>,
        /// Overwrite files in the folder that Curricle did not write, or that changed since.
        #[arg(long)]
        replace: bool,
        #[arg(long)]
        dry_run: bool,
    },

    /// Where the work stands.
    Status,
    /// What happened, in order.
    History,
    /// Delete a source with everything that rests on it, or take back one approved fact.
    Forget {
        /// `s2` for a source, `f7` for a fact.
        source: String,
        #[command(flatten)]
        deletion: Deletion,
    },
    /// Copy the workspace to a new folder.
    Backup { folder: PathBuf },
    /// Bring a backup into this folder.
    Restore { backup: PathBuf },
    /// Delete the whole workspace.
    Delete(Deletion),

    /// Install the skill for the AI agents on this computer.
    Install {
        /// Which agents; without it, those found here.
        #[arg(long, value_enum)]
        agent: Vec<Agent>,
        /// For every project of this user.
        #[arg(long)]
        global: bool,
        /// Let Claude Code run the loop commands in this folder without asking each time.
        ///
        /// These include `submit`, through which approvals travel: Claude Code can then record them
        /// without asking you. Only `curricle config --strict true` keeps approvals in your terminal.
        #[arg(long)]
        allow: bool,
        /// Replace files that were changed by hand.
        #[arg(long)]
        force: bool,
        #[arg(long)]
        dry_run: bool,
    },
    /// Bring the installed skills to the version of this engine.
    Update {
        #[arg(long)]
        dry_run: bool,
    },
    /// Remove the installed skills. Workspaces stay.
    Uninstall {
        #[arg(long)]
        global: bool,
        #[arg(long)]
        dry_run: bool,
    },
    /// Check the installation and the workspace.
    Doctor,
    /// Print a JSON schema, or their names.
    Schema { name: Option<String> },
    /// What this version can do.
    Capabilities,
    /// Completions for a shell.
    Completions { shell: Shell },
}

#[derive(Debug, Subcommand)]
enum TaskCommand {
    /// Print the open task again.
    Show,
    /// Allow three more answers.
    Retry,
}

#[derive(Debug, Subcommand)]
enum IdentityCommand {
    /// Add a contact. Without a value it is asked here, and the agent never sees it.
    Add {
        #[arg(value_enum)]
        field: Contact,
        value: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum JobCommand {
    /// Open an application from a posting.
    Add {
        /// File, https address, or - for stdin.
        target: String,
        /// Name of the application.
        #[arg(long)]
        name: Option<String>,
        /// Language of the resume, when it is not the one of the posting.
        #[arg(long, value_enum)]
        lang: Option<Language>,
    },
    /// Open an application without a posting.
    General {
        #[arg(long)]
        name: Option<String>,
        #[arg(long, value_enum)]
        lang: Option<Language>,
    },
    List,
    /// Go back to another application.
    Use {
        id: String,
    },
}

pub(crate) fn run() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            // Help and version are results, not errors.
            if !e.use_stderr() {
                let _ = e.print();
                return ExitCode::SUCCESS;
            }
            // The options could not be parsed, so `--json` is looked for by hand.
            let json = std::env::args_os().skip(1).take_while(|a| a != "--").any(|a| a == "--json");
            let message = e.to_string();
            let out = Out { json, quiet: false, verbose: false };
            if json {
                return out.failure(&Failure::usage(message.trim_end()));
            }
            out.show(message.trim_end());
            return ExitCode::from(Exit::Usage as u8);
        }
    };
    let out = Out { json: cli.json, quiet: cli.quiet, verbose: cli.verbose };
    let started = std::time::Instant::now();
    let result = execute(cli, out);
    out.debug(format!("{} ms", started.elapsed().as_millis()));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(f) if out.json && f.reported => ExitCode::from(f.exit as u8),
        Err(f) => out.failure(&f),
    }
}

fn execute(cli: Cli, out: Out) -> Result {
    let place = cli.workspace;
    let open = || Workspace::open(place.as_deref());
    let wish = |w: Wish| steps::wish(open()?, w, out);
    match cli.command {
        Command::Init { folder, lang } => {
            let folder = folder.or_else(|| place.as_deref().map(holder)).unwrap_or_else(|| ".".into());
            inspect::init(&folder, lang.into(), out)
        }
        Command::Next { protocol } if protocol != PROTOCOL => Err(Failure::new(
            Exit::Refused,
            "protocol_version_mismatch",
            format!(
                "the skill speaks protocol {protocol} and this engine {PROTOCOL}: run `curricle update`, or update the engine"
            ),
        )),
        Command::Next { .. } | Command::Task(TaskCommand::Show) => steps::next(open()?, out),
        Command::Submit { task, file } => steps::submit(open()?, &task, file.as_deref(), out),
        Command::Task(TaskCommand::Retry) => steps::retry(open()?, out),
        Command::Approve => person::approve(open()?, out),

        Command::Ingest { done: true, .. } => import::done(open()?, out),
        Command::Ingest { targets, recursive, exclude, voice, third_party, pasted, dry_run, .. } => {
            let kind = if voice {
                SourceKind::Voice
            } else if third_party {
                SourceKind::ThirdParty
            } else {
                SourceKind::Own
            };
            let choice = Choice { recursive, exclude: &exclude };
            import::ingest(open, &targets, choice, kind, pasted, dry_run, out)
        }
        Command::Normalize { target } => import::normalized(&target, out),
        Command::Extract { source } => wish(Wish::Extract(source)),
        Command::Discover => wish(Wish::Discover),
        Command::Profile => inspect::profile(&open()?, out),
        Command::Evidence { id } => inspect::evidence(&open()?, id.as_deref(), out),
        Command::Identity(IdentityCommand::Add { field, value }) => {
            let field = match field {
                Contact::Email => ContactField::Email,
                Contact::Phone => ContactField::Phone,
                Contact::Link => ContactField::Link,
            };
            person::add_contact(open()?, field, value, out)
        }
        Command::Interview => wish(Wish::Interview),
        Command::Voice { again: true } => wish(Wish::Voice),
        Command::Voice { again: false } => {
            let ws = open()?;
            out.result(curricle_core::view::voice(&ws.career), &ws.career.voice)
        }
        Command::Config { lang, reviews, strict, forbid, allow, disable, enable } => {
            let reviews = reviews.map(|r| match r {
                Depth::Quick => ReviewDepth::Quick,
                Depth::Standard => ReviewDepth::Standard,
                Depth::Full => ReviewDepth::Full,
            });
            person::config(
                open()?,
                Changes { language: lang.map(Into::into), reviews, strict, forbid, allow, disable, enable },
                out,
            )
        }

        Command::Job(JobCommand::Add { target, name, lang }) => {
            import::job(open()?, Some(&target), lang.map(Into::into), name.as_deref(), out)
        }
        Command::Job(JobCommand::General { name, lang }) => {
            import::job(open()?, None, lang.map(Into::into), name.as_deref(), out)
        }
        Command::Job(JobCommand::List) => inspect::jobs(&open()?, out),
        Command::Job(JobCommand::Use { id }) => inspect::use_job(open()?, &id, out),
        Command::Analyze => wish(Wish::Analyze),
        Command::Match { again: true } => wish(Wish::Match),
        Command::Match { again: false } => inspect::alignment(&open()?, false, out),
        Command::Gaps => inspect::alignment(&open()?, true, out),

        Command::Compose { variant, again } => wish(Wish::Compose { variant, again }),
        Command::Refine { request } => {
            wish(Wish::Refine(Some(request.join(" ")).filter(|r| !r.trim().is_empty())))
        }
        Command::Lint { file, lang } => inspect::lint(open, file.as_deref(), lang.map(Into::into), out),
        Command::Critique { role } => wish(Wish::Review(role)),
        Command::Challenge => wish(Wish::Review("critic".into())),
        Command::Layout => wish(Wish::Layout),
        Command::Render { preview: true, template } => {
            let template = template.map(|t| match t {
                Look::Classic => Template::Classic,
                Look::Technical => Template::Technical,
                Look::Executive => Template::Executive,
            });
            files::preview(&open()?, template, out)
        }
        Command::Render { .. } => files::render(open()?, out),
        Command::Ats { file } => files::ats(open, file.as_deref(), out),
        Command::Compare => inspect::compare(&open()?, out),
        Command::Validate => inspect::validate(&open()?, out),
        Command::Audit => package::audit(&open()?, out),
        Command::Export { to, replace, dry_run } => {
            package::export(open()?, to.as_deref(), replace, dry_run, out)
        }

        Command::Status => inspect::status(&open()?, out),
        Command::History => inspect::history(&open()?, out),
        Command::Forget { source, deletion } => {
            package::forget(open()?, &source, deletion.yes, deletion.dry_run, out)
        }
        Command::Backup { folder } => package::backup(&open()?, &folder, out),
        Command::Restore { backup } => {
            let into = match &place {
                Some(place) => holder(place),
                None => std::env::current_dir()?,
            };
            package::restore(&backup, &into, out)
        }
        // Not opened: a workspace that does not load can still be deleted.
        Command::Delete(deletion) => package::delete(place.as_deref(), deletion.yes, deletion.dry_run, out),

        Command::Install { agent, global, allow, force, dry_run } => {
            install::install(&agent, global, allow, force, dry_run, out)
        }
        Command::Update { dry_run } => install::update(dry_run, out),
        Command::Uninstall { global, dry_run } => install::uninstall(global, dry_run, out),
        Command::Doctor => inspect::doctor(open, out),
        Command::Schema { name } => inspect::schema(name.as_deref(), out),
        Command::Capabilities => inspect::capabilities(out),
        Command::Completions { shell } => {
            let mut text = Vec::new();
            clap_complete::generate(shell, &mut Cli::command(), "curricle", &mut text);
            let script = String::from_utf8_lossy(&text);
            out.result(&script, &json!({ "shell": shell.to_string(), "script": script }))
        }
    }
}

/// The folder that holds the workspace that `--workspace` names.
fn holder(place: &Path) -> PathBuf {
    if !place.ends_with(FOLDER) {
        return place.to_path_buf();
    }
    place.parent().filter(|p| !p.as_os_str().is_empty()).map_or_else(|| ".".into(), Path::to_path_buf)
}
