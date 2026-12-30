<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="" width="88">
</p>

<h1 align="center">Kobo Bifrost Reports</h1>

<p align="center">
  KoboToolbox submissions, written into the Excel and Word files your office already uses.
</p>

<p align="center">
  <a href="https://github.com/sankalpa-adhikari-sa/kobo-bifrost-reports/releases/latest"><b>Download</b></a> for Windows, macOS and Linux
  &nbsp;·&nbsp; <a href="docs/guide.md">Guide</a>
  &nbsp;·&nbsp; <a href="CHANGELOG.md">What is new</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/set-up-dark.webp">
  <img src="docs/images/set-up.webp" alt="An Excel file with two lists, for approved and not approved applications. Each column shows which question of the form goes there.">
</picture>

Does someone in your office copy answers from KoboToolbox into an Excel file, or type them into one letter after the other? This desktop app does that for you.

Give it your own file once and show which answer goes where. After that, one click makes a new, filled file. Headings, merged cells, borders, formulas and the lines for signatures stay as they are. It works with any form and any file, in any language.

## How it works

### 1. Show it once

The app fills in the columns it recognises by their headings. For the rest, drag a question onto a cell.

<img src="docs/images/drag.gif" alt="A question is dragged onto an empty column. Then the finished file is shown with all answers.">

### 2. See the result

Look at the finished file before you make it. In this one, approved and not approved applications each have their own list on the same sheet, and the totals add up again.

<img src="docs/images/result.webp" alt="The finished sheet with twelve approved and four not approved applications, and a total under each list.">

### 3. Create the file

As often as you like. New submissions are in the next file, and a file you already have is never replaced.

## What it can do

### Write letters and contracts

Put square brackets around everything that changes in your Word file, such as `[Applicant's name]`. The app fills in what it finds in the form and asks you for the rest. Rows, chapters and photos are repeated as often as needed, and each submission can get a letter of its own.

<img src="docs/images/word.webp" alt="A grant agreement in Word. Green blanks are filled in from the form, yellow ones are asked for.">

### Find mistakes before your reader does

Missing answers, submissions sent twice, and numbers or dates that stand out. Correct them in the app, leave them out, or say that they are fine. Nothing changes in KoboToolbox.

<img src="docs/images/check.webp" alt="The check found one submission that was maybe sent twice and one unusually high amount.">

### Keep track of documents

See for each submission which letters and contracts are made and which are still missing. Write a date or a name once, and it is in all of them.

<img src="docs/images/documents.webp" alt="A list of submissions. Dots show how many of the two documents of each one are made.">

### Work by itself

Get a new file every hour, day or week, also when the window is closed, and only when something changed.

<img src="docs/images/automatic.webp" alt="A report that is made every Monday at 8:00.">

### And more

- Several lists on one sheet, each with its own conditions, order and groups. A list grows down or to the right.
- One file for everything, or one for each submission, district or project.
- One row for each household member, or for each entry of any other repeating group.
- Fields in the Excel file that you write yourself, such as `[place]` or `[day]`: the app asks for them once and puts them wherever they are.
- Photos in the file, ✓ and ✗ instead of Yes and No, and dates, amounts and land units the way your office writes them.
- Answers about the same person from a second form.
- The setup of a report to share with a colleague, and a backup of everything for a new computer.
- Nepali dates and digits, amounts in lakhs, and land in kattha or ropani, for offices in Nepal.
- Help from Claude, if you turn it on with a key of your own: it finds questions for open blanks, writes first drafts and reads scanned papers.

The [guide](docs/guide.md) says where to find each of these.

## Your data stays with you

- The app only reads from KoboToolbox. It never changes anything there.
- Submissions are stored on your computer, and you can make files without internet.
- There is no account to make, and no server of ours in between.
- Your KoboToolbox token is kept in the password store of your computer.
- Help from Claude is off until you turn it on. Then it sends only what the button you click needs, and the guide says [what that is](docs/guide.md#help-from-claude).

## Install

Get the file for your computer from the [newest release](https://github.com/sankalpa-adhikari-sa/kobo-bifrost-reports/releases/latest):

| Your computer | The file that ends with |
| --- | --- |
| Windows | `x64-setup.exe` |
| Mac with an Apple chip (M1 or newer) | `aarch64.dmg` |
| Ubuntu, Debian, Linux Mint | `amd64.deb` |
| Fedora, openSUSE | `x86_64.rpm` |
| Arch Linux, Manjaro, EndeavourOS, Omarchy | `x86_64.pkg.tar.zst`, then `sudo pacman -U` and the name of the file |
| Another Linux | `amd64.AppImage`. Allow it to run as a program, then open it |

Windows and macOS do not know this app yet, so they show a warning the first time:

- **Windows:** click **More info**, then **Run anyway**.
- **macOS:** close the message, open **System Settings**, then **Privacy & Security**, and click **Open Anyway** next to the name of the app.

Up to version 0.1.1 the app was called Kobo Excel Builder. The new one finds your reports, files and settings by itself, and on Windows and Linux it takes the place of the old one. On macOS, an update inside the app keeps the old name in **Applications**: it is the new app, so do not remove it. Only when you see both names there, remove Kobo Excel Builder.

You also need an account on a KoboToolbox server. The app asks for its address and your API token when it starts, and has a button that opens the page where you find the token.

## For developers

The app is made with [Tauri](https://tauri.app), Rust and React. [Development](docs/development.md) says how to run it, what is where, and how a new version is made.
