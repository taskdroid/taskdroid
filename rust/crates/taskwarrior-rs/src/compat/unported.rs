//! Upstream test files with nothing to port to the library.
//!
//! Every method in these files tests the `task` CLI itself: report
//! rendering, colour and terminal output, command-line parsing, helper
//! commands or hook scripts. Files with some library behaviour keep their
//! notes next to their ports instead.

// n/a: burndown.test.py::*, calendar.test.py::*, columns.test.py::*,
//      custom.test.py::*, custom.recur_ind.test.py::*, custom.tag_ind.test.py::*,
//      feature.print.empty.columns.test.py::*, format.test.py::*,
//      history.test.py::*, hyphenate.test.py::*, info.test.py::*,
//      list.all.projects.test.py::*, reports.test.py::*, stats.test.py::*,
//      summary.test.py::*, timesheet.test.py::*, uda_report.test.py::*,
//      encoding.test.py::*, tw-1999.test.py::*
//   Reports, report columns and their rendering.

// n/a: color.cmd.test.py::*, color.rules.test.py::*, tw-1379.test.py::*,
//      fontunderline.test.py::*, diag.test.py::*, diag_color.test.py::*,
//      debug.test.py::*, feedback.test.py::*, logo.test.py::*, nag.test.py::*,
//      news.test.py::*, obfuscate.test.py::*, special.test.py::*,
//      verbose.test.py::*, version.test.py::*
//   Colour, diagnostics, verbosity and other terminal output.

// n/a: abbreviation.test.py::*, alias.test.py::*, args.test.py::*,
//      confirmation.test.py::*, quotes.test.py::*, rc.override.test.py::*,
//      read-only.test.py::*, sequence.test.py::*, sugar.test.py::*,
//      feature.559.test.py::*
//   Command-line parsing, prompts and command dispatch.

// n/a: append.test.py::*, prepend.test.py::*, substitute.test.py::*,
//      tw-295.test.py::*
//   CLI modification syntax (`append`, `prepend`, `/from/to/`); the library
//   sets the whole description.

// n/a: bash_completion.test.py::*, calc.test.py::*, partial.test.py::*,
//      edit.test.py::*, exec.test.py::*, shell.test.py::*, helpers.test.py::*,
//      ids.test.py::*, unique.test.py::*
//   CLI commands and helper commands (`calc`, `edit`, `exec`, `_ids`,
//   `_unique`, completion).

// n/a: hooks.env.test.py::*, hooks.on-add.test.py::*, hooks.on-exit.test.py::*,
//      hooks.on-launch.test.py::*, hooks.on-modify.test.py::*
//   Hook scripts run by the CLI.

// n/a: template.test.py::*
//   Upstream's template for new test files.

// not ported: taskrc.test.py::*
//   Upstream @unittest.skip (generating a default .taskrc needs a tty).
