package com.lumevo.labelstudio.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.R
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.text.DateFormat
import java.util.Date

private val RoleNames = mapOf("owner" to "Owner", "admin" to "Admin", "editor" to "Editor", "print" to "Print-only")
private fun roleName(r: String) = RoleNames[r] ?: "Member"
private fun roleTip(r: String) = when (r) {
    "owner" -> "Everything, including billing"
    "admin" -> "Designs labels and manages people, not billing"
    "editor" -> "Designs and saves labels, and prints"
    else -> "Prints the team's labels and fills in their data. Free on Team and Business."
}
private fun day(ms: Long) = if (ms <= 0) "" else DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(ms))
private fun whenText(ms: Long) = DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT).format(Date(ms))
internal fun JSONArray?.objects(): List<JSONObject> = if (this == null) emptyList() else (0 until length()).map { getJSONObject(it) }

/** Colour of the plan's badge. */
@Composable
fun planColor(p: PlanInfo): Color = when {
    p.source == "trial" && p.trialDaysLeft <= 3 -> pal.warning
    p.source == "trial" -> pal.accent
    p.source == "subscription" || p.source == "internal" -> pal.success
    p.source == "offline" -> pal.warning
    else -> pal.muted
}

/** On Home: the trial and its days left, or a nudge when the plan fell back to Free. */
@Composable
fun PlanBanner(s: AppState) {
    val p = s.plan
    val text = when (p.source) {
        "trial" -> "${p.title}. Every feature is on; after that, the Free plan unless you choose one."
        "offline" -> "LL Studio has not reached the internet for 14 days, so it works as the Free plan for now."
        else -> return
    }
    val color = planColor(p)
    Row(
        Modifier.padding(horizontal = 12.dp, vertical = 4.dp).fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(color.copy(alpha = 0.10f))
            .clickable(onClickLabel = "See your plan") { s.screen = Screen.Plan }.padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Ic(R.drawable.ic_star, null, tint = color)
        Spacer(Modifier.width(10.dp))
        Text(text, color = pal.text, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f))
        Ic(R.drawable.ic_chevron_right, null, tint = pal.muted)
    }
}

/** Other computers and phones print on the plan already: add a station, choose a plan, or not now. */
@Composable
fun StationLimitDialog(s: AppState) {
    val (used, limit) = s.stationLimit ?: return
    val p = s.plan
    val addable = p.takesStations
    AlertDialog(
        onDismissRequest = { s.stationLimit = null },
        icon = { Ic(R.drawable.ic_printer, null, tint = pal.warning) },
        title = { Text(if (limit == 1) "Another computer or phone prints on your plan" else "All $limit print stations on your plan are in use") },
        text = {
            Text(
                (if (limit == 1) "Your plan prints from one computer or phone, on any number of printers. " else "$used computers and phones printed in the last 30 days, each on any number of printers. ") + when {
                    !p.canBill -> "Ask the team's owner to add a print station."
                    addable -> "Add this phone to your plan, or remove one you no longer use."
                    else -> "Choose a plan with more of them, or remove the one you no longer use."
                },
            )
        },
        confirmButton = {
            if (p.canBill) {
                TextButton({
                    s.stationLimit = null
                    s.openBilling(if (addable) "station" else "upgrade")
                }) { Text(if (addable) "Add a station" else "Choose a plan", fontWeight = FontWeight.SemiBold) }
            }
        },
        dismissButton = {
            Row {
                TextButton({ s.stationLimit = null; s.screen = Screen.Plan }) { Text("Stations in use") }
                TextButton({ s.stationLimit = null }) { Text("Not now") }
            }
        },
    )
}

@Composable
private fun Meter(name: String, used: Int, limit: Int?, hint: String) {
    val full = limit != null && used >= limit
    Column(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(name, fontWeight = FontWeight.Medium, modifier = Modifier.weight(1f))
            Text(PlanInfo.of(used, limit), color = if (full) pal.warning else pal.text, fontWeight = FontWeight.SemiBold)
        }
        LinearProgressIndicator(
            progress = { if (limit == null) 0f else (used.toFloat() / limit.coerceAtLeast(1)).coerceIn(0f, 1f) },
            color = if (full) pal.warning else pal.accent,
            trackColor = pal.border,
            modifier = Modifier.fillMaxWidth().padding(vertical = 6.dp).height(6.dp).clip(RoundedCornerShape(3.dp)),
        )
        Text(hint, color = pal.muted, style = MaterialTheme.typography.bodySmall)
    }
}

/** Settings > Plan & usage. */
@Composable
fun PlanScreen(s: AppState) {
    val scope = rememberCoroutineScope()
    LaunchedEffect(Unit) { s.loadPlan(true) }
    val p = s.plan
    val d = p.details
    var removing by remember { mutableStateOf<JSONObject?>(null) }
    removing?.let { pr ->
        AlertDialog(
            onDismissRequest = { removing = null },
            title = { Text("Remove ${pr.optString("name")} from the plan?") },
            text = { Text("Another computer or phone can print in its place, but this one cannot print on the plan for 30 days. Up to 3 can be removed per 30 days.") },
            confirmButton = { TextButton({ removing = null; scope.launch { s.releaseStation(pr.optString("key")) } }) { Text("Remove", color = pal.danger) } },
            dismissButton = { TextButton({ removing = null }) { Text(T("Cancel")) } },
        )
    }
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar("Plan & usage", s::back) { IconAction(R.drawable.ic_refresh, "Check again") { s.refreshPlan() } }
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Chip(p.title, planColor(p))
                if (p.org.isNotBlank()) Text("  ${p.org} · ${roleName(p.role)}", color = pal.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            Text(
                when (p.source) {
                    "community" -> "Your own LL Studio server: no limits on printers, devices or labels. Outgrown it? LL Studio Cloud runs it for you, with roles, logs, live data and the Print API; see \"Moving to LL Studio Cloud\" in the server guide."
                    "trial" -> "A trial until ${day(d?.optLong("trialEnds") ?: 0)}. Nothing is deleted when it ends."
                    "offline" -> "LL Studio could not check your plan for 14 days, so it works with the basics until it reaches the server again."
                    "none" -> "Signed out: LL Studio works on this phone only."
                    else -> "${p.name} plan."
                },
                color = if (p.source == "offline") pal.warning else pal.muted,
            )
            if (p.offline && p.source != "offline") Text("Offline: using the plan as checked on ${day(p.checked)}.", color = pal.warning, style = MaterialTheme.typography.bodySmall)

            SectionTitle("Usage")
            Panel(Modifier.fillMaxWidth()) {
                Column(Modifier.padding(14.dp)) {
                    val usage = d?.optJSONObject("usage")
                    if (usage?.has("stations") == true) Meter("Print stations", p.stationsUsed, p.stations, "Computers and phones that print on printers of their own, each on as many as you like. One counts once it prints, and stops counting after 30 days unused.")
                    usage?.optJSONObject("stations")?.optJSONArray("list").objects().forEach { pr ->
                        Row(Modifier.fillMaxWidth().padding(start = 8.dp, top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(pr.optString("name"), maxLines = 1, overflow = TextOverflow.Ellipsis, color = if (pr.optBoolean("locked")) pal.muted else pal.text)
                                Text("Last printed ${day(pr.optLong("last"))}" + if (pr.optBoolean("locked")) " · over the limit" else "", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                            }
                            if (p.canManage || p.role == "owner") TextButton({ removing = pr }) { Text("Remove") }
                        }
                    }
                    usage?.optJSONObject("printers")?.let { pr ->
                        Text("Printers: ${pr.optInt("used")} in use, no limit", color = pal.muted, modifier = Modifier.padding(top = 6.dp))
                        if (!pr.isNull("rule")) Text("Your plan is from before print stations: ${pr.optInt("rule")} printers also print from any other computer or phone.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    }
                    HorizontalDivider(Modifier.padding(vertical = 8.dp), color = pal.border)
                    Meter("Editors", p.editorsUsed, p.editors, "People who design and save labels.")
                    if (p.team) Text("Print-only people: ${p.printOnly} (free, unlimited)", color = pal.muted, modifier = Modifier.padding(top = 6.dp))
                    if (p.devicesFlagged) Text("Many devices are signed in to this plan. Each person should use their own account: invite them to the team.", color = pal.warning, modifier = Modifier.padding(top = 6.dp))
                }
            }

            com.lumevo.labelstudio.edition.current.PlanExtras(s)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton({ s.screen = Screen.Team }, Modifier.weight(1f)) { Text("Team") }
                com.lumevo.labelstudio.edition.current.screens(s).forEach { e ->
                    OutlinedButton({ s.editionScreen = e.key; s.screen = Screen.EditionPage }, Modifier.weight(1f)) { Text(e.title) }
                }
            }
        }
    }
}

/** Settings > Team: people, roles, invitations, joining a team. */
@Composable
fun TeamScreen(s: AppState) {
    val scope = rememberCoroutineScope()
    val clipboard = LocalClipboardManager.current
    var team by remember { mutableStateOf<JSONObject?>(null) }
    var reload by remember { mutableIntStateOf(0) }
    var email by remember { mutableStateOf("") }
    var role by remember { mutableStateOf("editor") }
    var invited by remember { mutableStateOf<JSONObject?>(null) }
    var code by remember { mutableStateOf("") }
    var confirm by remember { mutableStateOf<Pair<String, () -> Unit>?>(null) }
    LaunchedEffect(reload) { team = s.team() }
    val p = s.plan
    fun change(what: String, args: JSONObject = JSONObject(), after: (JSONObject) -> Unit = {}) = scope.launch {
        s.teamChange(what, args)?.let { after(it); reload++ }
    }
    Column(Modifier.fillMaxSize().background(pal.raised)) {
        TopBar("Team", s::back)
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            // Workspaces: the own one and any teams joined.
            val orgs = p.details?.optJSONArray("orgs").objects()
            if (orgs.size > 1) {
                var open by remember { mutableStateOf(false) }
                Box {
                    OutlinedButton({ open = true }, Modifier.fillMaxWidth()) {
                        Text("Working in: " + (orgs.firstOrNull { it.optBoolean("current") }?.optString("name") ?: ""), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    DropdownMenu(open, { open = false }) {
                        orgs.forEach { o ->
                            DropdownMenuItem({ Text("${o.optString("name")} (${roleName(o.optString("role"))})") }, {
                                open = false
                                change("switchTo", JSONObject().put("orgId", o.optString("id"))) { s.say("Switched. Labels and the plan now come from ${o.optString("name")}.") }
                            })
                        }
                    }
                }
            }
            if (!p.team) {
                Panel(Modifier.fillMaxWidth()) {
                    Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text("Teams come with Team and Business", fontWeight = FontWeight.SemiBold)
                        Text("Invite editors and any number of print-only people, share one label library, and see who printed what.", color = pal.muted)
                        if (p.canBill) Button({ s.openBilling("upgrade", "team") }, colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill)) { Text("See Team plans") }
                    }
                }
            }
            val t = team
            if (t != null) {
                val manage = t.optBoolean("canManage")
                val meOwner = t.optString("role") == "owner"
                val roles = t.optJSONArray("roles")?.let { a -> (0 until a.length()).map { a.getString(it) } }.orEmpty().filter { it != "owner" && (meOwner || it != "admin") }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(t.optJSONObject("org")?.optString("name").orEmpty(), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                    val ed = t.optJSONObject("editors")
                    Text("Editors " + PlanInfo.of(ed?.optInt("used") ?: 0, ed?.takeIf { !it.isNull("limit") }?.optInt("limit")), color = pal.muted)
                }
                if (p.inTeam && (t.optString("role") == "owner" || t.optString("role") == "admin")) Panel(Modifier.fillMaxWidth()) {
                    ChoiceRow(R.drawable.ic_share_2, "Shared items", "Who can use each label, printer and data file", trailing = { Ic(R.drawable.ic_chevron_right, null, tint = pal.muted) }) { s.screen = Screen.Shared }
                }
                SectionTitle("People")
                Panel(Modifier.fillMaxWidth()) {
                    Column {
                        t.optJSONArray("members").objects().forEachIndexed { i, m ->
                            if (i > 0) HorizontalDivider(color = pal.border)
                            val mRole = m.optString("role")
                            val you = m.optBoolean("you")
                            val editable = manage && !you && mRole != "owner" && (meOwner || mRole != "admin")
                            var menu by remember { mutableStateOf(false) }
                            Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                                Column(Modifier.weight(1f)) {
                                    Text(m.optString("email") + if (you) " (you)" else "", maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text(roleName(mRole), color = pal.muted, style = MaterialTheme.typography.bodySmall)
                                }
                                if (editable) {
                                    Box {
                                        IconAction(R.drawable.ic_more, "Change ${m.optString("email")}") { menu = true }
                                        DropdownMenu(menu, { menu = false }) {
                                            roles.filter { it != mRole }.forEach { r ->
                                                DropdownMenuItem({ Text("Make ${roleName(r).lowercase()}") }, { menu = false; change("setRole", JSONObject().put("userId", m.optString("id")).put("role", r)) })
                                            }
                                            if (meOwner) DropdownMenuItem({ Text("Make owner") }, {
                                                menu = false
                                                confirm = "Make ${m.optString("email")} the owner? They get billing; you become an admin." to { change("transfer", JSONObject().put("userId", m.optString("id"))) }
                                            })
                                            DropdownMenuItem({ Text("Remove from team", color = pal.danger) }, {
                                                menu = false
                                                confirm = "Remove ${m.optString("email")} from the team? The team keeps the labels they shared; their devices lose the team's at the next sync." to { change("remove", JSONObject().put("userId", m.optString("id"))) }
                                            })
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if (manage) {
                    SectionTitle("Invite someone")
                    OutlinedTextField(email, { email = it.trim() }, label = { Text("Their email") }, singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email), modifier = Modifier.fillMaxWidth())
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        roles.forEach { r -> Chip(roleName(r), if (r == role) pal.accent else pal.muted, Modifier.clickable { role = r }) }
                    }
                    Text(roleTip(role), color = pal.muted, style = MaterialTheme.typography.bodySmall)
                    Button(
                        { change("invite", JSONObject().put("email", email).put("role", role)) { invited = it; email = "" } },
                        enabled = email.contains('@'),
                        colors = ButtonDefaults.buttonColors(containerColor = pal.accentFill),
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("Invite") }
                    invited?.let { inv ->
                        Panel(Modifier.fillMaxWidth()) {
                            Column(Modifier.background(pal.accentSoft).padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                Text("Send this to ${inv.optString("email")}:", fontWeight = FontWeight.SemiBold)
                                Text(inv.optString("code"), fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.titleLarge)
                                Text("They sign in to LL Studio with that email, then Settings > Team > Join a team, and enter the code. It works for 14 days.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                                TextButton({ clipboard.setText(AnnotatedString(inv.optString("link"))); s.say("Link copied") }) { Text("Copy link") }
                            }
                        }
                    }
                    val invites = t.optJSONArray("invites").objects()
                    if (invites.isNotEmpty()) {
                        SectionTitle("Waiting to join")
                        invites.forEach { i ->
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Column(Modifier.weight(1f)) {
                                    Text(i.optString("email"))
                                    Text("${roleName(i.optString("role"))} · until ${day(i.optLong("expires"))}", color = pal.muted, style = MaterialTheme.typography.bodySmall)
                                }
                                TextButton({ change("revoke", JSONObject().put("id", i.optString("id"))) }) { Text("Withdraw") }
                            }
                        }
                    }
                }
                if (!meOwner) TextButton({ confirm = "Leave this team? Its labels, printers and data files go from this phone at the next sync, and the team keeps what you shared. You go back to your own workspace." to { change("leave") { s.say("You left the team.") } } }) { Text("Leave this team", color = pal.danger) }
            }
            SectionTitle("Join a team")
            Text("The labels, printers and data files you keep in the cloud are shared with the team you join, and you get the team's.", color = pal.muted, style = MaterialTheme.typography.bodySmall)
            Row(verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(code, { code = it.trim().uppercase().take(12) }, label = { Text("Invitation code") }, singleLine = true, modifier = Modifier.weight(1f))
                Spacer(Modifier.width(8.dp))
                Button({ change("join", JSONObject().put("code", code)) { o -> code = ""; s.say("You joined ${o.optJSONObject("org")?.optString("name") ?: "the team"}.") } }, enabled = code.length >= 6) { Text("Join") }
            }
        }
    }
    confirm?.let { (question, action) ->
        AlertDialog(
            onDismissRequest = { confirm = null },
            text = { Text(question) },
            confirmButton = { TextButton({ confirm = null; action() }) { Text("Yes", color = pal.danger) } },
            dismissButton = { TextButton({ confirm = null }) { Text(T("Cancel")) } },
        )
    }
}
