# Issue Tracker: Local Markdown

This repo tracks issues and PRDs as markdown files under `.scratch/`.

## Conventions

- Each feature gets one directory: `.scratch/<feature-slug>/`.
- A PRD is stored at `.scratch/<feature-slug>/PRD.md`.
- Implementation issues are stored at `.scratch/<feature-slug>/issues/<NN>-<slug>.md`, starting at `01`.
- Triage state is recorded near the top of each issue file as a `Status:` line. Use the role strings from `triage-labels.md`.
- Comments and conversation history should be appended under a `## Comments` heading.

## When a Skill Says "Publish to the Issue Tracker"

Create the appropriate markdown file under `.scratch/<feature-slug>/`, creating directories as needed.

## When a Skill Says "Fetch the Relevant Ticket"

Read the referenced markdown file. The user will usually provide a path or issue filename.
