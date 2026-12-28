# Changelog

What changed in each LL Studio release. The first line under a version is the summary the
apps show on their update bar; the rest is shown on GitHub and at p2label.com/changelog.
Write new changes under "Unreleased"; `node tools/release/release.mjs X.Y.Z` turns that
section into the release.

## 0.15.1 (2026-12-28)
Labels in every language, automatic sync, inches, and a guide from spreadsheet to labels on the PC: 0.15.0 for every edition.

- **The community edition** gets the changes of 0.15.0 with this version. The official edition is the same as 0.15.0.

## 0.15.0 (2026-12-28)
Labels in every language, automatic sync, inches, and a guide from spreadsheet to labels on the PC.

- **Hindi, Tamil, Bengali, Arabic, Thai, Chinese and every other writing system** print as they are written: letters join, vowels stand in their place, and Arabic and Hebrew run from right to left, also next to numbers and English. On the PC, the phone, in PDFs and on arcs.
- **No more empty boxes.** A letter your font lacks comes from an installed font that has it. If no font has it, the app says so.
- **Text without spaces wraps.** Chinese, Japanese and Thai text goes on in the next line.
- **New labels sync by themselves** on plans with sync, to every device you sign in on. One switch keeps new labels on this device instead. Labels you already had stay where they are until you choose “Sync all of them”.
- **New objects find a free place** on the PC, instead of landing on top of the others.
- **A name for a new label.** The first save asks for one and suggests the first words on the label.
- **Usage sharing asks first.** The official apps share nothing until you agree, also after an update. Creating an account shows the terms and the privacy policy, and says what is still missing.
- **From a spreadsheet to labels on the PC.** Choose the columns and the size of your roll. The label opens with the name, the details and the barcode in place.
- **Serial numbers without codes.** Click Serial under a text or a barcode and set the start, the step and the digits. Dates have a list of formats, and a field that is asked when you print shows its name instead of its code.
- **Inches.** Lengths follow the units your computer or phone is set to, and one click changes them. “4 in” or “10 cm” can be typed anywhere. Label sizes in inches, such as 4 × 6, are in the lists.
- **The phone held sideways** shows the label and its tools side by side, also when printing.
- **Squeezed text is noticed.** When words are pressed so narrow that they are hard to read, the app says so before you print.
- **Ready-made labels fit your country.** Outside India they show your own currency, and leave out MRP and FSSAI lines.
- **More of the phone app in 11 Indian languages:** the properties, spreadsheets, printers and the account.
- **Easier to read and find on the PC.** Help opens with F1, long messages can be read in full, Cut and Paste have their own icons, and the side panel no longer covers the label in a small window.

## 0.13.1 (2026-12-28)
What you see is what prints: every record is checked first, and four faults on labels are fixed.

- **The right record on the phone.** When a record had a wrong barcode number, the phone kept showing the record before it under the new number. It now shows the record itself, with the object it cannot draw crossed out and the reason below.
- **A data column replaces the sample.** On the phone, tapping a column for a new barcode put it behind the sample number, and the barcode was wrong without a word. It now takes the sample's place.
- **The check digit under the bars.** An EAN or UPC number typed without its last digit had that digit in the bars but not in the number below. Now it is in both.
- **Every record is checked,** not only the first. The print screen names the record that cannot print and the ones whose words do not fit, and a click takes you there. Error messages say “Record 34” instead of nothing.
- **Letters a font does not have.** The app says so before they print as empty boxes, and warns that Hindi, Arabic and similar writing can come out in the wrong shape.
- **Pictures match the print.** A PNG or JPG made on the phone leaves out objects marked “do not print”, as the PDF did already.

## 0.13.0 (2026-12-26)
A proper Windows installer, and USB printers on Linux.

- **Windows installer.** Puts LL Studio in the Start menu and in the list of installed apps, without administrator rights. Your labels and settings stay when you remove it. The zip is still there.
- **Works on a fresh Windows.** On a PC without Microsoft's Visual C++ runtime the app did not start. It no longer needs it.
- **No graphics driver needed.** On a virtual machine or a PC without an OpenGL driver the window closed at once. LL Studio now draws with DirectX there.
- **USB printers on Linux.** Add a printer, USB: the app finds it and prints without a driver. If Linux does not allow it yet, the app shows the command that does.

## 0.12.1 (2026-12-24)
Small things that got in the way: the font search, clicking inside a border, and clearer barcode messages.

- **Searching for a font** on the PC no longer closes the font list.
- **Clicking inside a border or an empty frame** selects the object inside it, on the PC and the phone. Click the line of the border, or where nothing else is, for the border itself.
- **A wrong barcode number is explained.** “The last digit is a check digit and should be 1” instead of a technical error, for every barcode type.
- **An accented letter in a Codabar barcode** no longer closes the app.
- **Table rows line up.** In low rows, a cell with a g, p or y stood a little higher than its neighbours.
- **Fonts from your own server.** The community edition asks the server you use for its font library. Without a server, Line Emoji on the phone explains how to add its free font from a file.

## 0.12.0 (2026-12-24)
Unlimited printers on every plan, and labels that print when your ERP saves a file.

- **Unlimited printers on every plan,** Free too. LL Studio Cloud counts print stations instead: the computers and phones that print on printers of their own. Free and Solo have two, so your PC and your phone both print. Subscriptions from before this change keep their old rule as well, whichever lets a print out.
- **File drop** (official edition, Business and Enterprise). Choose a folder, a label and a printer, and every CSV or Excel file another program saves there prints by itself. Printed files are put away, and one that fails says why.
- **Clearer privacy wording.** The switch for app usage says who gets it: the LL Studio developers, to improve the app.

## 0.11.1 (2026-12-23)
A quantity your spreadsheet rounds on screen no longer prints the wrong number of labels.

- **Rounded quantities.** Excel can show 2.5 as 3, or 0.4 as 0. LL Studio printed what was shown; now it stops, names the record and says what is really in the cell. The labels themselves still print what the sheet shows. A data file you attached before keeps its old values until you attach it again.
- **One date and time** on every page of a PDF or a set of pictures, also when saving them passes midnight.
- **Warnings before printing** follow the printer driver when its resolution changes.
- **Rate it on Google Play.** In the Play version, “Rate LL Studio” in the settings opens the app's page in the Play Store.

## 0.11.0 (2026-12-23)
Works on a PC with its lid closed or without a screen, opens only once, and is quicker.

- **Lid closed, or no monitor.** Used from afar (RustDesk, AnyDesk, TeamViewer), the window stood still until the lid was opened, because it waited for a screen that was off. It no longer waits for one.
- **One LL Studio at a time,** on Windows and Linux. Starting it again brings the open window to the front, and a label file you open goes to that window.
- **A quicker start.** The window no longer waits for Windows to list the printers.
- **Quicker sync.** The app keeps its connection open between checks instead of making a new one each time, and fetches several labels at once. It asks the server no more often than before.
- **Templates stay smooth** with hundreds of labels: only the ones on screen are drawn.

## 0.10.1 (2026-12-23)
Long runs print steadily and can be stopped, and the app warns before a label is wasted: 0.10.0 for every edition.

- **The community edition** gets the changes of 0.10.0 with this version.
- **Activity and print log** use the whole width of the window, and say “10 labels” in plain words (official edition).

## 0.10.0 (2026-12-23)
Long runs print steadily and can be stopped, and the app warns before a label is wasted.

- **A look before you print.** The print panel says when text runs off the label, a code is too close to the edge or to something else, or its bars are too fine to scan. Click the warning to go to the object. It looks at the resolution of your printer and never stops a print.
- **Long runs go out in parts,** on the PC and the phone. Thousands of labels need no more memory than a few dozen, and the whole run is checked before the first label prints.
- **Stop on the phone.** A long print can be stopped between parts. The app says how many labels were sent, and only those are counted. The count stays on the print page until the next print; after a print that failed on the way, it reminds you to check the printer first. Editing the label while it prints, or opening another, no longer changes the labels still to come.
- **One date for the whole print.** Dates and times are those of the moment the print began, also when it runs past midnight.
- **A print that breaks off on the PC** says at least how many labels went out, and notes them in the history. It now also notices when a network printer drops the connection halfway.
- **Prints take turns.** A print from another device waits until the one under way is done, so the two never mix.
- **Copies start at 1 for every label you open** on the phone, as on the PC. The number of the last label no longer carries over.
- **Zebra printers get much smaller jobs,** so labels start sooner over Bluetooth and slow networks. If a printer prints rubbish from them, turn on “Plain picture data” in its settings, or “Reliable sending” on the phone.
- **Ready-made labels with bars that scan.** Eighteen of them, mostly small jewellery and price labels, had bars too fine for an ordinary 203 dpi printer. QR codes on them now keep the full white margin the standard asks for.
- **A server’s own error text is no longer shown.** With a server older than the app, it could repeat what you had just typed. You now see what to do instead.
- **The print history on the PC** now notes how many labels each print made, not always one.
- **Zebra cutters** cut after every so many labels, also when you print several copies of each.
- **Printer files** hold as many labels as you like, and picture exports no longer fill the memory.

## 0.9.8 (2026-12-23)
A guide that walks you through the real screens, and a clearer app on small windows and with large text.

- **New guide, on the PC and the phone.** It opens each page and lights up the button to use: pick a size, add text, save, choose a printer, print. It moves on when you do it. Skip it, or choose Later and continue when it suits you. Settings starts it again.
- **Small windows** keep New, Open, Save, Undo, Redo and Print in reach. What does not fit moves into a “more” menu.
- **The print panel says why it cannot print**, shows the printer’s state the same way everywhere and offers “Try again” when a printer does not answer. It also says when ticked records are not part of the run.
- **Data tab:** the record list has column headers, with amounts lined up on the right.
- **Sign-in** has labelled fields and fits its card. Your own server is under “Server”.
- **Easier to read and to use without a mouse:** stronger colours, a clear frame around what the keyboard is on, and names for screen readers.
- **On Android,** a new object or picture lands in free space instead of on top of another, sizes read “2.2 mm”, tiles never cut off their text, and printing without a printer takes you to adding one. The guide, Home, the editor’s tools and the main print settings are in all 11 Indian languages the app offers.
- **Numbered labels side by side, made on the phone,** number every label. Before, only the first of each row carried a number and the others were skipped. A series of one prints one label, not a whole row.
- **Typing a counter by hand on the phone** no longer closes the app while it is half written.
- **On the phone, a new object always opens its settings.** Sometimes they closed again at once.
- **Barcodes made from a sheet on the phone** keep the clear space scanners need on both sides.
- **A numbered series still open from last time** prints all its labels on the PC. After a restart it offered only the first row.
- **On the phone, the last letters typed** are kept when you close an object’s settings straight away.
- **Letters such as g, p and y are no longer cut off** at the bottom in ready-made labels and other low text boxes.

## 0.9.7 (2026-12-22)
Spreadsheets print exactly as they look, and your work is safer on the phone and the PC.

- **Excel dates, prices and codes** print as the sheet shows them: 31/03/2027, 12.50 and 00123, with any words the cell’s format adds. On the PC and the phone.
- **CSV files from any program** open: semicolons, tabs, accents and "Unicode text". Blank rows no longer print blank labels, and a column without a name no longer stops the import. A column named “date” prints the sheet’s date, not today’s.
- **How many of each:** choose a column of the sheet under Data › Copies on the PC, as on the phone. Labels side by side work too, the Print button counts the real number of labels, and PDF and picture exports follow the same numbers. A quantity such as 1,200 is read correctly, and one that is not a number is pointed out instead of skipped.
- **Opening an old file never replaces a newer saved label.** You see the newer one, or choose which you want.
- **On Android, unsaved work comes back** after the system closed the app. Importing two different files with the same name keeps both.
- **Zebra printers** go back to the right way up after a label printed upside down.
- **Printing by keyboard** asks for a second press first, so a stray Enter never starts a print.
- A corrected barcode answer can be printed at once. Ticked rows no longer carry over to another sheet. Exporting a numbered series saves every number.
- **A rare crash is gone** on PCs with a saved Bluetooth printer: it could happen while the app checked whether the printer was nearby.
- Signing in no longer freezes the window, and Stop works when the connection drops while another device prints.

## 0.9.6 (2026-12-19)
Open Account from the profile icon and recover saved labels more safely.

- On Windows and Linux, the profile icon opens **Account** beside **Plan & usage** and **Team**. Use the plan badge to go straight to usage.
- Templates keeps a backup of its index. If the index is damaged, you can open recoverable labels in read-only mode and save separate copies.
- Cancelling an open operation keeps unsaved edits marked. A stale window cannot silently overwrite another window's saved template.
- Remote printing rejects incomplete or oversized page selections. If a selection is too large, send fewer pages at a time.
- On Android, choose **More → Select object** to edit an item by name and position without tapping it on the canvas.

## 0.9.5 (2026-12-18)
Save a shared label to send its changes, find online printers first and check for app updates.

- Saving a cloud label sends that label straight away. Other active devices check for changes about every eight seconds. Offline devices catch up when they reconnect.
- The printer list keeps devices grouped. Choose **Show more** to see offline printers.
- Windows and Linux offer **Check for updates** in the status bar, the menu beside Save and on the sign-in screen.
- Follow the four-step guide from printer setup to sync. Choose **Restart the guide** in Settings to see it again.
- App usage events replace daily counts. When sharing is on, Lumevo uses your account email while signed in. Community asks first. Change this in Privacy on Android or Templates › Account › Privacy and usage data on desktop.

## 0.9.4 (2026-12-17)
Sync from the toolbar and choose how LL Studio starts with Windows.

- **Sync** beside the grid controls sends saved changes and fetches updates. When signed out, it opens the account panel.
- **Start with Windows** in the tray menu now offers Off, Open window, or Minimized to tray. Existing background startup settings stay selected.
- **Quieter background operation.** Hidden windows skip editor rendering. Failed Team and Automation requests wait for a retry, and the Team tab has a refresh button.
- **Safer updates.** The desktop updater now keeps its own staging and recovery files. It leaves unrelated .old and .new files alone and keeps Linux executable permissions.
- **Account changes.** Switching accounts or servers no longer automatically uploads the previous account's saved labels. Choose which local labels to share from Templates.
- **Printing.** Clicking the printer status while reviewing a print job no longer submits it.

## 0.9.3 (2026-12-15)
Teams share their labels, printers and data files by default, and owners and admins choose who can use what.

- **A team's labels, saved printers and data files are shared with everyone in it.** New labels
  are shared from the start. What members already had in the cloud moves into the team by itself.
  Theme, settings and the print history in the app stay with each person.
- **Print on a teammate's printer:** printers connected to anyone's PC or phone in the team
  appear in the printer list, while LL Studio is open there.
- **Restrict an item:** owners and admins choose who can use a label, printer or data file:
  everyone, chosen people, or only the owner and admins. It is under Shared items in both apps
  and on the website. A restricted item leaves everyone else's devices at their next sync.
- **Restore what was deleted** for 30 days (owners and admins, in the same place).
- **Joining and leaving:** you bring what you keep in the cloud to the team you join. When someone
  leaves, the team keeps its items and they go from that person's devices.
- Scheduled printing, the Print API and Shopify orders print the team's labels straight from the apps.
- Running your own server? Update it to share with a team; older servers keep syncing as before.

## 0.9.2 (2026-12-09)
A new sign-in page with Google's own account picker, GS1 DataBar, MicroPDF417 and MaxiCode, and the LL logo as the app icon.

- **Continue with Google, done in the app:** on Android the phone's own Google account picker
  opens instead of the browser. On Windows and Linux the browser still shows Google's page
  (Google allows nothing else on a computer), and it hands the sign-in straight back to the app.
- **GS1 DataBar** (Omnidirectional, Limited and Expanded), **MicroPDF417** and **MaxiCode**
  barcodes, also when opening a Zebra ZPL file.
- **Printer status on Android:** network Zebra and TSPL printers show whether they are ready,
  out of paper or ribbon, open or paused.
- **A clearer sign-in page:** Google first, then email and password; "Use your own server" moved
  to the foot, and Google is hidden when a server of your own is chosen. The page fits the screen.
- **The community edition can use LL Studio Cloud:** a 14-day trial of every feature, then the
  free plan, or your own server as before.
- **New app icon:** the LL label logo from p2label.com, on Windows, Linux and Android.
- **Fields asked at print:** an empty field now stops the print (and says which), so no label
  goes out with a blank; the fields line up with the rest of the print panel.

## 0.9.1 (2026-12-08)
Open Zebra ZPL files, fields asked at print, and Code 11, MSI and Plessey barcodes.

- **Open ZPL and .prn files:** a Zebra label opens as an editable label: text, barcodes, boxes,
  circles, lines and graphics, with serial numbers as counters and ^FN fields as data columns.
- **Asked at print:** put `{{ask:Batch}}` (or `{{ask:Batch=A1}}` with a default) in any text or
  barcode, and the print panel asks for the value before each print, on PC and phone.
- **Code 11, MSI and Plessey barcodes**, with their check digits.
- **Printer status:** network Zebra and TSPL printers show in the print panel whether they are
  ready, out of paper or ribbon, open or paused.
- **Back on LL Studio Cloud:** a device still set to the old account server moves over by
  itself and stays signed in.

## 0.9.0 (2026-12-08)
Cutters and peelers, GS1 barcodes, QR codes for Wi-Fi and contacts, and Continue with Google.

- **Cutter, peeler and rewinder:** printer settings now say what happens after printing:
  tear off, peel off (dispenser), cut every N labels, cut once at the end of the job, or
  rewind. For TSPL (TSC, Xprinter…), ZPL (Zebra) and receipt printers.
- **Black-mark and continuous rolls:** label sensing by gap, black mark (with its height) or
  continuous paper. Zebra printers can also be set to direct thermal or thermal transfer.
- **GS1-128 and GS1 DataMatrix:** type the elements as (01)…(17)…(10)…; check digits, lengths
  and dates are checked, and separators go where GS1 needs them.
- **QR code builder:** make a code that joins a Wi-Fi network, saves a contact, opens a web
  page, starts an email, text message or call, or shows a map location.
- **Continue with Google** on the sign-in screen, for LL Studio Cloud accounts, in every edition.
- **Name and company** when making an account; a new account confirms its email first.
- **Anonymous usage data:** the official apps send counts of feature use once a day (switch in
  settings); the community edition asks first. Never labels, files or account details.
- **Feedback:** after a week of use the apps ask how LL Studio is working for you.

Your own server now installs from a ready-made image: two files and one command.

- **Server image on GitHub:** `ghcr.io/p2labelstudio/ll-studio-server` for x86-64 and
  ARM64 (Raspberry Pi). `docker compose` pulls it; no clone or build needed, and upgrading
  is `docker compose pull && docker compose up -d`.
- **Developer docs** at p2label.com/docs: installing, settings, remote access, backups,
  building from source and publishing your own builds.
- `setup.sh` no longer writes a broken address into `.env` when run outside Linux and macOS.
- **The Android community app is called LL Studio Community**, so it is told apart from the
  LL Studio Cloud app on the same phone.
- **Switching to LL Studio Cloud** has a step-by-step guide at p2label.com/docs/cloud.

## 0.8.0 (2026-12-05)

LL Studio now lives at p2label.com, keeps itself up to date, and is open source.

- **Open source.** The community edition (the apps and a server you run yourself) is on
  GitHub under the AGPL-3.0, with no limits on printers, devices or labels.
- **Updates in the app.** LL Studio checks for new versions once a day and installs them
  when you say so. Every update is signed; the app installs nothing whose signature does
  not match.
- **Android app.** The same engine as the desktop: design, print with data, Bluetooth and
  USB (OTG) printers, AirPrint/IPP network printers, and pictures from the gallery.
  Bluetooth and USB printers have Connect and Disconnect buttons on the Printers screen.
- **Linux.** A build for x86-64 (Debian 12, Ubuntu 22.04 and newer).
- **285 ready-made templates** in 16 subjects (shipping, retail and price, food, cable,
  warehouse, laboratory, round labels and more), each drawn for its stock size, with
  full-text search.
- **Sync across PCs and phones.** Sign in to your own server (or LL Studio Cloud) and your
  labels, printers, print history, data files and the light/dark setting follow you.
- **Print on another device's printer.** Send a label from your phone to the PC beside the
  printer, or the other way round, over the internet or straight across the local network.
- **More printers without drivers.** On Windows: network (port 9100), serial/COM, USB and
  Bluetooth LE printers directly. Dothantech (Weida, WePrint, Detonger DP and LD series)
  printers in their own language; Niimbot, Phomemo and cat printers (experimental).
- **Pictures for thermal printing.** Black-and-white conversion with threshold or dither,
  level, brightness, contrast and invert, applied at the printer's resolution.
- **Icons, clipart, 33 border styles and a font library** of open-licence fonts, added
  with one click.
- **PDF pages and export.** Print PDF pages (such as marketplace shipping labels), and
  export labels as PDF, PNG or JPG.
- **Canvas controls.** Zoom, fit, centre, zoom to selection and 1:1 on desktop and phone,
  and a Back to label button when the label is out of view.
- **Sharper text.** Condensed and bold text are drawn by the rasteriser, so thin printers
  no longer show notched letters.
- **Forgot your password?** Ask for a reset code by email from the sign-in screen.
- **Team invitations by email.** Inviting someone sends them the link and code.
- **New home: p2label.com.** Accounts, sync and printing through your other devices run
  on LL Studio Cloud at api.p2label.com; your account page is app.p2label.com. Installed
  apps move over by themselves.

## 0.7.0 (2026-10-24)

BarTender files open natively, and the editor is rebuilt.

- **Native BarTender (.btw) files.** Text, paragraph text, Code 128 and QR codes, tables,
  pictures and shapes are read directly, and edits save back into the original document.
- **Printer languages.** Raw TSPL, ZPL and ESC/POS jobs through the Windows spooler, with
  darkness, speed and gap set on the printer, and jobs followed until the spooler takes
  them, so offline or out-of-paper is reported.
- **A rebuilt editor.** Smart snapping, rulers, groups, alignment and distribution, layers
  and undo per action.
- **Print as a side panel.** The label stays on screen as the preview while you step
  through records and print them one by one.
- **Every barcode verified to scan** at 203 and 300 dpi.
- **Data fields.** Counters, serial numbers and dates, such as {{serial:0001}} and
  {{date+90d}}, that work with or without a data file.
- **Faster rendering**, and dialogs that no longer grow off the screen.
