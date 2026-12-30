# Kobo Excel Builder

A desktop app that writes KoboToolbox submissions into the Excel and Word files your office already uses. It works with any form and any file, in any language.

You give it your own file once and show which answer goes where. After that, one click makes a new, filled file. Headings, merged cells, borders, formulas and the lines for signatures stay as they are.

## Using the app

1. **Connect.** Choose your KoboToolbox server and paste your API token. The app has a button that opens the page where you find it.
2. **Make a report.** Choose the form, then the Excel or Word file you fill in by hand today.
3. **Set it up.** The app fills in the columns it recognises. For the rest, drag a question onto a cell or a blank, or click the place first and then the question. **See the result** shows the finished file before you make it.
4. **Create Excel file** or **Create Word file.** If some answers look odd, the app says so first. New files go to `Documents/Kobo Excel Builder`. A file that is already there is never replaced.

What a report can also do:

| You want | Where |
| --- | --- |
| Only some submissions, another order, or a part for each project | **List** |
| Several lists on one sheet, each with its own conditions, such as suitable and not suitable applications | Click the next table under **Lists on this sheet** in **List**, or drag a question onto its headings |
| One column for each submission, from left to right, instead of one row | **Each new entry goes** in **List** |
| Only the newest submission of each person | **List** |
| One row for each household member, or for each entry of any repeating group | **List** |
| One file for each submission, district or project | **File** |
| To leave out the columns of questions the form asked nobody in the file | **Leave out empty columns** in **List** |
| A column your Excel file does not have | Click a cell of the list, then **Add a column**. Your own file is not changed |
| Answers from a second form about the same person | **File** |
| ✓ and ✗ instead of Yes and No, another way to write dates and amounts, or land in another unit | Click the cell |
| Photos in the Excel file | Click the cell with the photo question, then **Write: The photo** |
| To find missing answers, submissions sent twice, and unusual numbers or dates | **Check the answers** on the report's page |
| To correct an answer, or leave a submission out | **Correct** in that check, or click an answer in **Forms** |
| A new file every hour, day or week | The report's own page |
| Automatic files also when the window is closed | **Settings** |
| The same report for a colleague | **Share the setup** in the report's menu, then **Open a shared report** on their Reports page |
| Nepali dates and digits, amounts as 1,49,589.00, and land in kattha or ropani | **Dates and amounts** in **Settings**. It is on by itself when the clock of the computer is set to Nepal |
| All reports on a new computer, or safe if this one breaks | **Save a backup** and **Open a backup** in **Settings** |

### Word files

In the Word file, put everything that changes in square brackets, such as `[Applicant's name]`. Save it as `.docx` or `.dotx`.

- The app fills in the blanks it can find an answer for. It asks for the others before it makes a file, and remembers what you wrote for the next time. A blank you leave empty stays yellow, so you can also finish it in Word.
- A part that is there several times is written as often as it is needed: rows of a table, a chapter for each project, a photo with its caption.
- A letter to one person becomes one file for each submission. You choose who gets one. What is different in each letter can be typed or pasted from Excel.
- Blanks can be worked out from other blanks, such as a grant of 50%, and amounts can be written in words, in English or Nepali.

| You want | Where |
| --- | --- |
| Another answer, a fixed text or a calculation in a blank | Click the blank |
| To say what a table or chapter is repeated for | Click the label above it |
| Only some submissions, such as one month or one project | **Submissions**, or the page that opens before a file is made |
| Only some submissions in one table or chapter, and others in the next | Click the label above it, then **Submissions** |
| To leave out a line you do not need this time | **Leave this line out** on that page |

A template can bring its own calculation: select the blank's content control in Word, open **Properties** on the **Developer** tab, and write it as the **Tag**, such as `=[Total cost]*50%`.

### Submissions and their documents

Open a form in **Forms** to see its submissions. **Documents** shows how many each of them has and still needs, such as 2 of 3 made, and you can filter by it. A document is any report that makes one file for each submission, so there is nothing more to set up: a new letter shows up for every submission.

- Click the number of a submission, or its documents, to open it. Write what only you know, such as the day of the agreement. Write it once, and all of its documents say the same, also when you make a letter for many submissions at once from its report.
- What is mostly the same for every submission, such as who signs or the budget number, is filled in as you wrote it the last time. If the form asks for a programme or project, that is the last submission in the same one.
- **Create documents** makes the ones you tick. Each goes to the folder of its report, where the files go that you make from the report itself.
- A new letter takes over from the letters you have how a blank with the same name is filled, so you set that up only once.

### Help from Claude

Claude is an online service of Anthropic that reads and writes text. The app works without it, and it is off until you turn it on in **Settings** with a key of your own. Anthropic bills your account there for what you use.

| You want | Where |
| --- | --- |
| Questions for the blanks or columns that are still open | **Find questions for open blanks** where you set up a report |
| A template from a finished letter without blanks | Choose the letter for a new report, then **Find them with Claude** |
| A first text for a passage you write yourself | **Write a draft** under the field |
| What a scan or photo of someone's papers says | **Read from papers** on the page of that submission |

Claude can be wrong. You see everything it finds before it is in a file, and you can undo it. Read a draft before you sign for it.

Nothing is sent until you click one of these buttons. Then it is what the help needs:

- For questions, the words of your file and the questions of the form, but no answers. For a template, all of the text in that letter.
- For a draft, the answers it is about, with names, and what is already written in the file. Answers about phone, ID and account numbers, photos and places on the map are left out, and so are long numbers and email addresses inside other answers.
- For papers, the pages you choose, as they are.

Anthropic keeps this for up to 30 days, and by default does not train its models with it. Make sure that your office may send people's details to such a service.

Good to know:

- The app only reads from KoboToolbox. It never changes anything there. Your corrections are kept on this computer and count for every report made here.
- The check only points things out. Automatic files are made without asking.
- Your token is kept in the password store of your computer. If there is none, it is in a file that only your user account can read, and Settings says so.
- Downloaded submissions stay on your computer, except for what you send to Claude, so you can also make files without internet. **Disconnect** in Settings removes them, the photos, your corrections, what you wrote for documents and the token. Save a backup first if you want to keep the corrections and texts.
- Automatic files are made while the app is running. **Keep working when the window is closed** starts it with the computer and leaves it running, with an icon by the clock. If it was not running at the time, the file is made when it starts.
- A shared report holds the setup and your Excel or Word file as it is, with anything already written in it. It holds no submissions and no token.
- A backup holds all reports with their files, your corrections and what you wrote for documents, so it can hold answers about people. It holds no token, no photos and no other submissions.
- Photos are made smaller to keep the files small, and the place where they were taken is removed from them. When a photo has not arrived in KoboToolbox yet, its file name is written instead.
- Excel files must be `.xlsx` or `.xlsm`, and Word files `.docx`, `.docm`, `.dotx` or `.dotm`. Open an old `.xls` or `.doc` file and save it in the new format first.

## Development

You need Node 24, pnpm, Rust 1.94 or newer, and the [system packages Tauri needs](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri dev      # the app, with live reload
pnpm test           # page logic
pnpm build          # type-check and build the page
cd src-tauri && cargo test
```

`cargo test` also writes the TypeScript types in `src/lib/bindings`. Run it after you change a type that the page uses.

To work on the help from Claude without a key, set `KOBO_CLAUDE_SERVER` to the address of a stand-in. Only development builds look at it; `src-tauri/tests/claude.rs` shows what it has to answer.

| Folder | What is in it |
| --- | --- |
| `src/pages`, `src/components` | The page: React, TanStack Router, Query, Table and Virtual, Base UI, StyleX, Pragmatic drag and drop |
| `src/lib/design.ts` | What dropping, moving and grouping do to a report's design |
| `src-tauri/src/kobo` | KoboToolbox: requests, forms and answers. All of them go through Rust, because KoboToolbox does not accept requests from a web page |
| `src-tauri/src/report` | From submissions and a design to values, and recognising columns. `writing.rs` says how dates and amounts are written in which country |
| `src-tauri/src/docx` | Finding the blanks and repeated parts of Word files, filling them, and making a template of a finished letter |
| `src-tauri/src/xlsx` | Reading and filling Excel files. Everything the app does not touch is kept as it was |
| `src-tauri/src/ai.rs` | What Claude is asked, and its answers. `core/help.rs` says what is sent, `report/facts.rs` which answers belong to a draft |
| `src-tauri/src/core.rs` | What the app can do; `commands.rs` offers it to the page |

Formulas are moved and calculated with [Formualizer](https://www.formualizer.dev/).

## Releases and updates

Installed apps look for a new version when they start and every six hours, and offer it in the app. They install only downloads signed with the project's key.

Once, before the first release:

1. Push this project to a **public** GitHub repository. Apps cannot download updates from a private one.
2. Add the contents of the private key file as a repository secret called `TAURI_SIGNING_PRIVATE_KEY`. If the key has a password, add it as `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

Keep a safe copy of that key. Without it, apps that are already installed can never be updated again. The matching public key is in `src-tauri/tauri.conf.json`.

For every release:

1. Raise `version` in `package.json`.
2. Commit, then push a tag with the same version, such as `v0.2.0`.
3. GitHub builds the app for Windows, macOS and Linux and makes a draft release. Try it, then publish it. Installed apps find it from then on.

The installers are not signed with a Windows or Apple certificate, so both systems show a warning the first time the app is opened. On Linux, the AppImage updates itself; the `.deb` and `.rpm` packages ask for the administrator's password when they update.
