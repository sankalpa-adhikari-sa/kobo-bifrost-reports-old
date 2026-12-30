# /// script
# dependencies = ["openpyxl>=3.1", "pillow"]
# ///
"""Makes office.xlsx, a made-up office form with everything that has to move when its list grows.

usage: uv run src-tauri/tests/fixtures/make.py
"""
import io, os, re, zipfile
from openpyxl import Workbook
from openpyxl.chart import BarChart, Reference
from openpyxl.comments import Comment
from openpyxl.drawing.image import Image
from openpyxl.formatting.rule import FormulaRule
from openpyxl.styles import Alignment, Border, Font, PatternFill, Side
from openpyxl.worksheet.datavalidation import DataValidation
from openpyxl.worksheet.table import Table
from PIL import Image as Picture

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "office.xlsx")
line = Side(style="thin")
box = Border(left=line, right=line, top=line, bottom=line)
center = Alignment(horizontal="center", vertical="center", wrap_text=True)

wb = Workbook()
ws = wb.active
ws.title = "चेकलिस्ट"
for r, text in enumerate(["नमुना कार्यालय", "आ.ब. २०८३/८४", "स्थान:", "मिति:"], 1):
    ws.cell(r, 1, text).font = Font(name="Kokila", size=14, bold=True)
    ws.cell(r, 1).alignment = center
    ws.merge_cells(start_row=r, end_row=r, start_column=1, end_column=9)
heads = ["क्र.सं.", "आवेदकको नाम", "ठेगाना", "मोबाईल नं.", "बजेट", "नागरिकता प्रतिलिपि", "अङ्क", "प्रतिशत", "कैफियत"]
widths = [6, 20, 22, 13, 11, 12, 8, 9, 18]
for c, (h, w) in enumerate(zip(heads, widths), 1):
    cell = ws.cell(5, c, h)
    cell.font, cell.alignment, cell.border = Font(name="Kokila", size=12, bold=True), center, box
    cell.fill = PatternFill("solid", fgColor="DDEBF7")
    ws.column_dimensions[cell.column_letter].width = w
ws.cell(6, 1, "(क) कार्यक्रम").font = Font(name="Kokila", size=12, bold=True)
ws.merge_cells("A6:I6")
old = [[1, "पुरानो एक", "ठाउँ १", "9800000001", 100, "Ö", 40], [2, "पुरानो दुई", "ठाउँ २", "9800000002", 200, "´", 60],
       [3, "पुरानो तीन", "ठाउँ ३", "9800000003", 300, "Ö", 80]]
for r, values in enumerate(old, 7):
    for c, v in enumerate([*values, f"=G{r}/$G$14*100", "पुरानो"], 1):
        cell = ws.cell(r, c, v)
        cell.font = Font(name="Symbol" if c == 6 else "Kokila", size=12)
        cell.alignment = Alignment(horizontal="center" if c != 2 else None, vertical="center", wrap_text=True)
        cell.border = box
    ws.cell(r, 8).number_format = "0.0"
    ws.row_dimensions[r].height = 20
ws["D10"], ws["E10"], ws["G10"] = "जम्मा", "=SUM(E7:E9)", "=AVERAGE(G7)"
ws["A12"], ws["G12"] = "तयार गर्ने", "सदर गर्ने"
ws.merge_cells("A12:C12"); ws.merge_cells("G12:I12")
ws["F14"], ws["G14"] = "पूर्णाङ्क", 100
ws["A12"].comment = Comment("यहाँ नाम लेख्नुहोस्", "office")
pick = DataValidation(type="list", formula1='"१,२"', allow_blank=True)
ws.add_data_validation(pick); pick.add("I7:I9")
ws.conditional_formatting.add("G7:G9", FormulaRule(formula=["$G7<50"], fill=PatternFill("solid", bgColor="F8CBAD")))
stamp = io.BytesIO(); Picture.new("RGB", (60, 30), "#2e7d32").save(stamp, "PNG")
picture = Image(stamp); picture.anchor = "D12"; ws.add_image(picture)
ws.print_area, ws.print_title_rows, ws.freeze_panes = "A1:I14", "5:5", "A6"
ws.page_setup.orientation, ws.page_setup.paperSize = "landscape", 9
ws.auto_filter.ref = "A5:I9"

total = wb.create_sheet("Summary")
total["A1"], total["B1"] = "Budget", "='चेकलिस्ट'!E10"
total["A2"], total["B2"] = "People", "=COUNTA('चेकलिस्ट'!B7:B9)"
chart = BarChart(); chart.add_data(Reference(ws, min_col=5, min_row=7, max_row=9)); total.add_chart(chart, "D2")

plain = wb.create_sheet("Table")
for row in [["Name", "Village", "Score"], ["old", "old", 1], ["old2", "old2", 2]]:
    plain.append(row)
plain.add_table(Table(displayName="People", ref="A1:C3"))
plain["E1"] = "=SUM(People[Score])"

card = wb.create_sheet("Card")
card["A1"], card["B1"], card["A2"], card["B2"] = "Name", None, "Visit", None

# Headings in two levels, numbered columns, and a column that is merged over two.
levels = wb.create_sheet("Levels")
for at, text in {"A1": "Applicants", "A2": "No", "B2": "Name", "C2": "Papers", "C3": "ID", "D3": "Tax", "E3": "Land",
                 "F2": "Remarks", "D7": "Approved by"}.items():
    levels[at] = text
for c, n in enumerate("१२३४५६", 1):
    levels.cell(4, c, n)
for area in ["A1:G1", "A2:A3", "B2:B3", "C2:E2", "F2:G3", "F4:G4", "F5:G5", "D7:E7"]:
    levels.merge_cells(area)
for row in levels["A2:G5"]:
    for cell in row:
        cell.border = box

# Two tables under each other, and what adds both up.
two = wb.create_sheet("Two")
for at, value in {"A1": "Decisions", "A2": "People", "A4": "Suitable", "A8": "Total", "C8": "=SUM(C6:C7)",
                  "A10": "Not suitable", "A13": "Total", "C13": "=SUM(C12)", "A15": "Together", "C15": "=C8+C13",
                  "A17": "Made by", "C17": "Approved by"}.items():
    two[at] = value
for r in (5, 11):
    for c, head in enumerate(["No", "Name", "Budget", "Share"], 1):
        cell = two.cell(r, c, head)
        cell.font, cell.border = Font(bold=True), box
for r, values in {6: [1, "old one", 10], 7: [2, "old two", 20], 12: [None, None, None]}.items():
    for c, v in enumerate([*values, f"=C{r}/C${8 if r < 8 else 13}"], 1):
        two.cell(r, c, v).border = box
two.merge_cells("A1:D1"); two.merge_cells("A17:B17"); two.merge_cells("C17:D17")
two.conditional_formatting.add("C6:C7", FormulaRule(formula=["$C6>3000"], fill=PatternFill("solid", bgColor="F8CBAD")))
two.conditional_formatting.add("C12", FormulaRule(formula=["$C12>3000"], fill=PatternFill("solid", bgColor="F8CBAD")))
two.print_area = "A1:D17"
total["A3"], total["B3"] = "Not suitable", "=COUNTA(Two!B12)"

# Tables that grow to the right, above and under one that grows down.
right = wb.create_sheet("Right")
for at, value in {"A1": "Visits", "A3": "Details", "B3": "Person 1", "C3": "Person 2", "D3": "Total",
                  "A4": "Name", "B4": "old one", "C4": "old two", "A5": "Budget", "B5": 10, "C5": 20, "D5": "=SUM(B5:C5)",
                  "A6": "Marks", "B6": 1, "C6": 2, "D6": "=AVERAGE(B6:C6)", "A7": "Share", "B7": "=B5/$D5", "C7": "=C5/$D5",
                  "A9": "Made by", "D9": "Approved by",
                  "A11": "No", "B11": "Name", "C11": "Budget", "D11": "Share", "D12": "=C12/C$13", "A13": "Total", "C13": "=SUM(C12)",
                  "A16": "Details", "B16": "Person 1", "A17": "Name", "A18": "Budget",
                  "A20": "Together", "B20": "=D5+C13+SUM(B18)"}.items():
    right[at] = value
for area in ("A3:D7", "A11:D13", "A16:B18"):
    for row in right[area]:
        for cell in row:
            cell.border = box
for at in ("A3", "B3", "C3", "D3", "A11", "B11", "C11", "D11"):
    right[at].font = Font(bold=True)
for col, width in zip("ABCD", (14, 12, 12, 9)):
    right.column_dimensions[col].width = width
right.merge_cells("A1:D1"); right["A1"].alignment = center
right.conditional_formatting.add("B5:C5", FormulaRule(formula=["B$5>3000"], fill=PatternFill("solid", bgColor="F8CBAD")))
most = DataValidation(type="whole", operator="lessThan", formula1="101"); right.add_data_validation(most); most.add("B6:C6")
right["D5"].comment = Comment("All of them", "office")
right.print_area = "A1:D20"
total["A4"], total["B4"] = "Visited", "=COUNTA(Right!B4:C4)"
raw = io.BytesIO(); wb.save(raw)

# As Excel writes a column of like formulas: once, then pointed at.
with zipfile.ZipFile(raw) as src, zipfile.ZipFile(OUT, "w", zipfile.ZIP_DEFLATED) as dst:
    for item in src.infolist():
        data = src.read(item)
        if item.filename == "xl/worksheets/sheet1.xml":
            text = data.decode()
            text, n = re.subn(r"<f>G7/\$G\$14\*100</f>", '<f t="shared" ref="H7:H9" si="0">G7/$G$14*100</f>', text)
            text, m = re.subn(r"<f>G[89]/\$G\$14\*100</f>", '<f t="shared" si="0"/>', text)
            assert (n, m) == (1, 2)
            data = text.encode()
        dst.writestr(item.filename, data)
print("wrote", OUT)
