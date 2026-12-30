# Guide

How to do things in Kobo Bifrost Reports. For what it is, see the [first page](../README.md).

## Make a report

1. **Connect.** Choose your KoboToolbox server and paste your API token. The app has a button that opens the page where you find it.
2. **Make a report.** Choose the form, then the Excel or Word file you fill in by hand today.
3. **Set it up.** The app fills in the columns it recognises. For the rest, drag a question onto a cell or a blank, or click the place first and then the question. **See the result** shows the finished file before you make it.
4. **Create Excel file** or **Create Word file.** If some answers look odd, the app says so first. New files go to `Documents/Kobo Bifrost Reports`, or to `Documents/Kobo Excel Builder` if you have that folder from before. A file that is already there is never replaced.

## What a report can also do

| You want | Where |
| --- | --- |
| Only some submissions, another order, or a part for each project | **List** |
| Several lists on one sheet, each with its own conditions, such as suitable and not suitable applications | Click the next table under **Lists on this sheet** in **List**, or drag a question onto its headings |
| One column for each submission, from left to right, instead of one row | **Each new entry goes** in **List** |
| Another list on the same sheet | Click a free cell, then **Another list** in **List**. It goes down at first; **Each new entry goes** turns it to the right |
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

## Fields you write yourself in an Excel file

Some of what is in the file is not in the form, such as the place, the day or who signs. In the Excel file, put its name in square brackets where it goes, such as `Place: [place]`. The app finds these fields when you make the report, and asks for them before it makes a file. What you wrote is still there the next time.

- Fields with the same name have the same text, on all sheets. Write it once.
- A field you leave empty stays marked in the file, so you can also finish it in Excel.
- In **Set up**, the tab **Fields** lists all of them, shows which are written, and is a place to write them. You can also click a cell and write its fields there. On the sheet they are yellow until you write them, then light green. One you leave empty on purpose is grey. A blue dot is on a field that you changed to another one; hold the mouse over it to see which one it was. A dashed line is around what is in marks in the file but not used yet: write it, or drag a question onto it.
- Other marks work too: `{place}`, `{{place}}`, `«place»`, `<place>`, or your own.
- Any other cell can be a field as well, without marks in the file. Your own file is not changed.
- The fields in the row of a list show what goes into its columns. Those get answers, so the app does not ask for them.

| You want | Where |
| --- | --- |
| The same text in fields with different names | **⋯** beside the field, then **Same text as** |
| Another name for a field | **Set up**, click the cell, then **⌄** beside the field. In **Name** you can also choose another field, and both have the same text. When there are many, type a part of its name or of what is written in it |
| To know which field it was before you chose another one | **Changed from** under its value, or **Also for** in the tab **Fields**. The arrow beside it changes it back |
| Another text in each cell of a field, such as three people who sign | **⋯**, then **Write each cell on its own** |
| Nothing in the file for a field | **⋯**, then **Leave it empty in the file** |
| To write a cell that has no marks | **Set up**, click the cell, then **Field** |
| An answer of the form in the place of a field | **Set up**, then drag the question onto the cell |
| To be asked for the fields in a report you made before the app had them | **Set up**, then **Fields**, then **Ask me** |
| Other marks than `[ ]` | **Set up**, then **Fields**, and choose what they look like at the bottom. **Something else…** is for your own |

When a report makes several files, a field is the same in all of them. For what is different in each, use an answer.

## Word files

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

## Submissions and their documents

Open a form in **Forms** to see its submissions. **Documents** shows how many each of them has and still needs, such as 2 of 3 made, and you can filter by it. A document is any report that makes one file for each submission, so there is nothing more to set up: a new letter shows up for every submission.

- Click the number of a submission, or its documents, to open it. Write what only you know, such as the day of the agreement. Write it once, and all of its documents say the same, also when you make a letter for many submissions at once from its report.
- What is mostly the same for every submission, such as who signs or the budget number, is filled in as you wrote it the last time. If the form asks for a programme or project, that is the last submission in the same one.
- **Create documents** makes the ones you tick. Each goes to the folder of its report, where the files go that you make from the report itself.
- A new letter takes over from the letters you have how a blank with the same name is filled, so you set that up only once.

## Help from Claude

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

## Good to know

- The app only reads from KoboToolbox. It never changes anything there. Your corrections are kept on this computer and count for every report made here.
- The check only points things out. Automatic files are made without asking.
- Your token is kept in the password store of your computer. If there is none, it is in a file that only your user account can read, and Settings says so.
- Downloaded submissions stay on your computer, except for what you send to Claude, so you can also make files without internet. **Disconnect** in Settings removes them, the photos, your corrections, what you wrote for documents and the token. Save a backup first if you want to keep the corrections and texts.
- Automatic files are made while the app is running. **Keep working when the window is closed** starts it with the computer and leaves it running, with an icon by the clock. If it was not running at the time, the file is made when it starts.
- A shared report holds the setup and your Excel or Word file as it is, with anything already written in it. It holds no submissions, no token and nothing you wrote into its fields.
- A backup holds all reports with their files, your corrections and what you wrote for documents, so it can hold answers about people. It holds no token, no photos and no other submissions.
- Photos are made smaller to keep the files small, and the place where they were taken is removed from them. When a photo has not arrived in KoboToolbox yet, its file name is written instead.
- Excel files must be `.xlsx`, `.xlsm`, `.xltx` or `.xltm`, and Word files `.docx`, `.docm`, `.dotx` or `.dotm`. Open an old `.xls` or `.doc` file and save it in the new format first.

## New versions

The app looks for a new version when it starts and every six hours, and offers it in the sidebar and in **Settings**. It installs only files signed with this project's key.

- On Windows, macOS and with the AppImage, it installs the new version by itself.
- The `.deb` and `.rpm` packages ask for the administrator's password.
- On Arch Linux, the button opens the download page. Install the new package with `sudo pacman -U` as you did the first time.
