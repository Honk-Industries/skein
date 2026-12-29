//! Built-in role Markdown templates and initial seed prompts written once by `skein config`.
//!
//! Role file discovery, inheritance, and permission resolution remain in `crate::role`.

/// The built-in conversation role with no file access.
pub(crate) const TALK_ROLE: &str = "talk";
/// The default user role from which roles without settings inherit.
pub(crate) const DEFAULT_LOOK_ROLE: &str = "look";

/// Built-in role definitions: `(name, default_settings_json, markdown_prompt)`.
/// A user-defined role with the same name takes precedence.
pub(crate) const BUILT_IN_ROLES: [(&str, Option<&str>, &str); 8] = [
    ("audit", None, include_str!("roles/audit.md")),
    ("debug", None, include_str!("roles/debug.md")),
    (
        "explore",
        Some(
            "{\n  \"like\": \"look\",\n  \"effort\": \"low\",\n  \"limits\": {\n    \"max_requests\": 10,\n    \"max_tool_calls\": 25,\n    \"max_wall_seconds\": 180\n  }\n}\n",
        ),
        include_str!("roles/explore.md"),
    ),
    ("plan", None, include_str!("roles/plan.md")),
    ("research", None, include_str!("roles/research.md")),
    ("review", None, include_str!("roles/review.md")),
    (
        TALK_ROLE,
        Some("{\n  \"like\": \"look\",\n  \"view\": null\n}\n"),
        include_str!("roles/talk.md"),
    ),
    ("test", None, include_str!("roles/test.md")),
];

/// Initial `system_prompt` written once into `~/.config/skein/roles/look.json` on platforms
/// with command sandboxing. Once written, the file belongs to the user.
pub const DEFAULT_LOOK_PROMPT: &str =
    "Answer from the files, and cite the file and line for each claim. If the directory has an AGENTS.md, read it first.";

/// Initial `system_prompt` written once into `~/.config/skein/roles/look.json` on platforms
/// without command sandboxing.
pub const DEFAULT_LOOK_NO_SANDBOX_PROMPT: &str =
    "You cannot access files. Answer from the information in the question, and say what other information you need.";

/// Initial `system_prompt` written once into `~/.config/skein/roles/edit.json`.
pub const DEFAULT_EDIT_PROMPT: &str =
    "Implement the requested change in the files, without unrelated modifications. If the directory has an AGENTS.md, read it first. Read a file before you change it, and review the result. Build and test it if that is possible without network access. At the end, report what you changed and what you could not verify.";
