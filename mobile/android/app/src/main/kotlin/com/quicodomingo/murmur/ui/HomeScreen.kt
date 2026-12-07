package com.quicodomingo.murmur.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.IconButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withStyle
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.quicodomingo.murmur.R
import com.quicodomingo.murmur.Store
import uniffi.murmur_mobile.MeetingRow
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.time.temporal.WeekFields
import java.util.Locale

/**
 * The list (docs/design/android/ANDROID.md, screens 1 and 2): the brand bar, the search, the
 * recording in progress on top and the meetings by day; "Grava" as an extended FAB at the bottom
 * right, which becomes "Gravant 12:34" while recording and goes back to it. A meeting just saved
 * says so in a snackbar with "Obre".
 */
@Composable
fun HomeScreen(store: Store, onOpen: (String) -> Unit, onOpenLive: () -> Unit, onNew: () -> Unit) {
    val c = LocalPalette.current
    var deleting by remember { mutableStateOf<MeetingRow?>(null) }
    var query by rememberSaveable { mutableStateOf("") }
    val live = store.live
    val sections = remember(store.meetings.toList()) { group(store.meetings.filter { it.id != live?.id }) }
    val labels = mapOf(
        Day.Today to stringResource(R.string.home_today), Day.Yesterday to stringResource(R.string.home_yesterday),
        Day.ThisWeek to stringResource(R.string.home_thisWeek), Day.Earlier to stringResource(R.string.home_earlier),
    )
    val snackbar = remember { SnackbarHostState() }
    val saved = stringResource(R.string.android_saved)
    val open = stringResource(R.string.android_open)
    LaunchedEffect(store.savedNotice) {
        val id = store.savedNotice ?: return@LaunchedEffect
        // Taken once it has shown: the list may still be coming in (the screen's fade) when it's set.
        val result = snackbar.showSnackbar(saved, open, duration = SnackbarDuration.Long)
        store.savedNotice = null
        if (result == SnackbarResult.ActionPerformed) onOpen(id)
    }
    val needsModels = store.models?.installed == false
    val empty = live == null && sections.isEmpty() && store.ready

    Scaffold(
        containerColor = c.background,
        snackbarHost = { SnackbarHost(snackbar) { Snackbar(it, shape = RoundedCornerShape(4.dp)) } },
        floatingActionButton = { if (!needsModels) RecordButton(store, onNew, onOpenLive) },
        bottomBar = { if (empty) StartChips(store) },
    ) { padding ->
        Box(Modifier.fillMaxSize().padding(padding)) {
            if (empty) Glow(Modifier.align(Alignment.Center))
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 96.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                item { BrandBar() }
                if (store.ready && !empty) item { SearchField(query) { query = it } }
                store.error?.let { e -> item { Text(e, color = c.recordingLabel, fontSize = 14.sp, modifier = Modifier.padding(4.dp)) } }
                if (query.isNotBlank()) {
                    val hits = store.search(query)
                    if (hits.isEmpty()) item { Text(stringResource(R.string.search_empty, query.trim()), color = c.textSecondary, fontSize = 14.sp, modifier = Modifier.padding(8.dp)) }
                    items(hits, key = { "${it.meetingId}-${it.kind}-${it.t}" }) { hit -> HitCard(hit) { onOpen(hit.meetingId) } }
                } else {
                    if (live != null) {
                        item { SectionTitle(labels.getValue(Day.Today)) }
                        item { LiveCard(store, onOpenLive) }
                    }
                    sections.forEach { (day, rows) ->
                        if (!(live != null && day == Day.Today)) item(key = "s-$day") { SectionTitle(labels.getValue(day)) }
                        items(rows, key = { it.id }) { row ->
                            MeetingCard(row, day, onClick = { onOpen(row.id) }, onLongClick = { deleting = row })
                        }
                    }
                }
            }
            if (empty) Empty(Modifier.align(Alignment.Center))
            if (needsModels) ModelsScreen(store, Modifier.align(Alignment.Center))
            // The engine takes a few seconds to load on slow phones: the mark, breathing, rather than an empty list.
            AnimatedVisibility(!store.ready && store.error == null && !needsModels, Modifier.align(Alignment.Center), enter = fadeIn(), exit = fadeOut(tween(250))) {
                Loading()
            }
        }
    }

    deleting?.let { row ->
        AlertDialog(
            onDismissRequest = { deleting = null },
            title = { Text(stringResource(R.string.meeting_delete)) },
            text = { Text(stringResource(if (row.fromComputer) R.string.meeting_deleteConfirmComputer else R.string.meeting_deleteConfirm)) },
            confirmButton = { TextButton({ store.delete(row.id); deleting = null }) { Text(stringResource(R.string.home_delete), color = c.recordingLabel) } },
            dismissButton = { TextButton({ deleting = null }) { Text(stringResource(R.string.meeting_cancel), color = c.textPrimary) } },
            shape = RoundedCornerShape(28.dp),
            containerColor = c.background, titleContentColor = c.textPrimary, textContentColor = c.textSecondary,
        )
    }
}

private enum class Day { Today, Yesterday, ThisWeek, Earlier }

private fun dateOf(row: MeetingRow): LocalDate = Instant.ofEpochMilli(row.createdAt.toLong()).atZone(ZoneId.systemDefault()).toLocalDate()

private fun group(rows: List<MeetingRow>): List<Pair<Day, List<MeetingRow>>> {
    val today = LocalDate.now()
    val week = WeekFields.of(Locale.getDefault())
    fun day(d: LocalDate) = when {
        d == today -> Day.Today
        d == today.minusDays(1) -> Day.Yesterday
        d.get(week.weekOfWeekBasedYear()) == today.get(week.weekOfWeekBasedYear()) && d.year == today.year -> Day.ThisWeek
        else -> Day.Earlier
    }
    return rows.sortedByDescending { it.createdAt }.groupBy { day(dateOf(it)) }.toList().sortedBy { it.first.ordinal }
}

/** Murmur's mark (the "m" with its echo) and the wordmark, in Space Grotesk (ANDROID.md: brand bar). */
@Composable
private fun BrandBar() {
    val c = LocalPalette.current
    val context = LocalContext.current
    var menu by remember { mutableStateOf(false) }
    val version = remember { runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull() ?: "" }
    Row(Modifier.fillMaxWidth().height(64.dp), verticalAlignment = Alignment.CenterVertically) {
        Logo(Modifier.size(32.dp), corner = 8.dp)
        Spacer(Modifier.width(10.dp))
        Text("murmur", color = c.textPrimary, fontSize = 24.sp, fontFamily = BrandFont, fontWeight = FontWeight.Bold, letterSpacing = (-0.5).sp, modifier = Modifier.weight(1f))
        // Until Configuració exists (ANDROID.md phase 6): the version and the diagnostic log for the test builds.
        Box {
            IconButton({ menu = true }) { Icon(painterResource(R.drawable.ic_more), stringResource(R.string.android_more), tint = c.textPrimary) }
            DropdownMenu(menu, { menu = false }, containerColor = c.background) {
                DropdownMenuItem({ Text(stringResource(R.string.android_sendLog), color = c.textPrimary) }, {
                    menu = false
                    com.quicodomingo.murmur.DiagLog.shareIntent(context)?.let { context.startActivity(it) }
                })
                DropdownMenuItem({ Text(stringResource(R.string.android_version, version), color = c.textSecondary, fontSize = 13.sp) }, {}, enabled = false)
            }
        }
    }
}

/**
 * The first time: the speech models (183 MB) don't fit in the app, so they're downloaded once,
 * with the progress and Atura, and a retry that carries on where it stopped.
 */
@Composable
private fun ModelsScreen(store: Store, modifier: Modifier) {
    val c = LocalPalette.current
    val status = store.models ?: return
    val size = android.text.format.Formatter.formatShortFileSize(LocalContext.current, status.bytes.toLong())
    val percent = if (status.bytes.toLong() > 0) (status.downloaded.toDouble() / status.bytes.toDouble() * 100).toInt() else 0
    Column(modifier.fillMaxWidth().padding(horizontal = 32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(stringResource(R.string.android_modelsTitle), color = c.textPrimary, fontSize = 28.sp, lineHeight = 34.sp, textAlign = TextAlign.Center)
        Text(stringResource(R.string.android_modelsText), color = c.textSecondary, fontSize = 16.sp, lineHeight = 23.sp, textAlign = TextAlign.Center)
        Text(stringResource(R.string.android_modelsSize, size), color = c.textTertiary, fontSize = 13.sp, textAlign = TextAlign.Center)
        Spacer(Modifier.height(8.dp))
        if (store.downloadingModels) {
            androidx.compose.material3.LinearProgressIndicator(
                progress = { percent / 100f }, color = c.textPrimary, trackColor = c.fillSubtle,
                modifier = Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(3.dp)),
            )
            Text(stringResource(R.string.android_modelsDownloading, percent.toString()), color = c.textSecondary, fontSize = 14.sp, style = Tabular)
            TextButton({ store.stopModelsDownload() }) { Text(stringResource(R.string.android_modelsStop), color = c.textPrimary) }
        } else {
            if (store.modelsFailed) Text(stringResource(R.string.android_modelsFailed), color = c.recordingLabel, fontSize = 14.sp, textAlign = TextAlign.Center)
            androidx.compose.material3.Button(
                { store.downloadModels() },
                colors = androidx.compose.material3.ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onAccent),
                shape = RoundedCornerShape(16.dp), modifier = Modifier.height(56.dp),
            ) {
                Text(stringResource(if (store.modelsFailed || status.downloaded.toLong() > 0) R.string.android_modelsRetry else R.string.android_modelsDownload), fontSize = 15.sp, fontWeight = FontWeight.Medium)
            }
        }
    }
}

/** Material 3's search bar, as a field: 56 dp, fully round, on the subtle fill. */
@Composable
private fun SearchField(query: String, onChange: (String) -> Unit) {
    val c = LocalPalette.current
    val placeholder = stringResource(R.string.home_searchAll)
    Row(
        Modifier.fillMaxWidth().height(56.dp).clip(RoundedCornerShape(28.dp)).background(c.fillSubtle).padding(start = 18.dp, end = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(painterResource(R.drawable.ic_search), null, tint = c.textSecondary, modifier = Modifier.size(22.dp))
        Spacer(Modifier.width(14.dp))
        Box(Modifier.weight(1f)) {
            if (query.isEmpty()) Text(placeholder, color = c.textSecondary, fontSize = 16.sp, maxLines = 1)
            BasicTextField(
                query, onChange, singleLine = true,
                textStyle = TextStyle(color = c.textPrimary, fontSize = 16.sp),
                cursorBrush = SolidColor(c.caret),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                modifier = Modifier.fillMaxWidth().semantics { contentDescription = placeholder },
            )
        }
        if (query.isNotEmpty()) {
            IconButton({ onChange("") }) {
                Icon(painterResource(R.drawable.ic_close), stringResource(R.string.search_close), tint = c.textSecondary, modifier = Modifier.size(20.dp))
            }
        }
    }
}

/** A search result: the meeting and the words found, highlighted (the engine marks them with STX…ETX). */
@Composable
private fun HitCard(hit: uniffi.murmur_mobile.SearchHit, onClick: () -> Unit) {
    val c = LocalPalette.current
    val snippet = buildAnnotatedString {
        var bold = false
        for (ch in hit.snippet) {
            when (ch) {
                '\u0002' -> bold = true
                '\u0003' -> bold = false
                else -> if (bold) withStyle(SpanStyle(color = c.textPrimary, fontWeight = FontWeight.SemiBold)) { append(ch) } else append(ch)
            }
        }
    }
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fillSubtle).clickable(onClick = onClick).padding(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        Text(hit.title, color = c.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(snippet, color = c.textSecondary, fontSize = 14.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
    }
}

/** The empty list's acid light, as on the iPhone: a radial glow behind the first words. */
@Composable
private fun Glow(modifier: Modifier) {
    val c = LocalPalette.current
    val strength = if (isSystemInDarkTheme()) 0.16f else 0.34f
    Box(modifier.size(420.dp).background(Brush.radialGradient(listOf(c.accent.copy(alpha = strength), c.accent.copy(alpha = 0f)))))
}

private val logoPath = PathParser().parsePathString("M60 140 V100 a18 18 0 0 1 36 0 V140 M96 100 a18 18 0 0 1 36 0 V140").toPath()

/** `echo` places the echo: 1 where the mark has it (+15, −15), 0 hidden right behind the "m". */
@Composable
fun Logo(modifier: Modifier = Modifier, corner: Dp = 9.dp, echo: Float = 1f) {
    val c = LocalPalette.current
    Canvas(modifier.clip(RoundedCornerShape(corner)).background(c.logoBackground)) {
        val k = size.minDimension / 140f
        scale(k, Offset.Zero) {
            translate(-30f, -30f) {
                translate(15f * echo, -15f * echo) {
                    drawPath(logoPath, c.logoBar2.copy(alpha = echo), style = Stroke(17f, cap = StrokeCap.Round, join = StrokeJoin.Round))
                }
                drawPath(logoPath, c.logoBackground, style = Stroke(27f, cap = StrokeCap.Round, join = StrokeJoin.Round))
                drawPath(logoPath, c.logoBar1, style = Stroke(17f, cap = StrokeCap.Round, join = StrokeJoin.Round))
            }
        }
    }
}

/**
 * While the engine loads: the mark large, its echo coming out from behind the "m" and going back
 * (Eco: every word is said and then written), and a quiet line below. Still with animations off.
 */
@Composable
private fun Loading() {
    val c = LocalPalette.current
    val context = LocalContext.current
    val still = remember {
        android.provider.Settings.Global.getFloat(context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
    }
    val echo = if (still) 1f else rememberInfiniteTransition(label = "loading").animateFloat(
        0.15f, 1f, infiniteRepeatable(tween(1100, easing = FastOutSlowInEasing), RepeatMode.Reverse), label = "echo",
    ).value
    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.semantics(mergeDescendants = true) {}) {
        // The ring (DESIGN.md: logoRing) keeps the black square from vanishing on a dark background.
        Logo(Modifier.size(96.dp).border(1.dp, c.logoRing, RoundedCornerShape(26.dp)), corner = 26.dp, echo = echo)
        Spacer(Modifier.height(20.dp))
        Text(stringResource(R.string.android_loading), color = c.textSecondary, fontSize = 15.sp)
    }
}

@Composable
private fun SectionTitle(text: String) {
    val c = LocalPalette.current
    Text(text, color = c.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 4.dp, top = 14.dp, bottom = 2.dp))
}

@Composable
private fun Empty(modifier: Modifier) {
    val c = LocalPalette.current
    Column(modifier.fillMaxWidth().padding(horizontal = 32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(stringResource(R.string.home_emptyTitle), color = c.textPrimary, fontSize = 28.sp, lineHeight = 34.sp, textAlign = TextAlign.Center)
        Text(stringResource(R.string.home_emptyText), color = c.textSecondary, fontSize = 16.sp, lineHeight = 23.sp, textAlign = TextAlign.Center)
        Text(stringResource(R.string.home_consent), color = c.textTertiary, fontSize = 13.sp, lineHeight = 18.sp, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 4.dp))
    }
}

/** Under the empty list: the meeting's language and who's in the room, as chips with their menus (the iPhone's start options). */
@Composable
private fun StartChips(store: Store) {
    val c = LocalPalette.current
    var menu by remember { mutableStateOf<String?>(null) }
    val languages = listOf("ca-es" to R.string.language_caEs, "ca" to R.string.language_ca, "es" to R.string.language_es)
    val language = languages.firstOrNull { it.first == store.language } ?: languages[0]
    Row(Modifier.fillMaxWidth().navigationBarsPadding().padding(start = 16.dp, end = 16.dp, bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Box {
            StartChip(R.drawable.ic_globe, stringResource(language.second), stringResource(R.string.start_languageTitle)) { menu = "language" }
            DropdownMenu(menu == "language", { menu = null }, containerColor = c.background) {
                languages.forEach { (code, label) ->
                    DropdownMenuItem({ Text(stringResource(label), color = c.textPrimary) }, { store.setLanguage(code); menu = null },
                        trailingIcon = { if (code == language.first) Icon(painterResource(R.drawable.ic_check), null, tint = c.textPrimary, modifier = Modifier.size(18.dp)) })
                }
            }
        }
        Box {
            val room = store.moreInRoom
            StartChip(if (room) R.drawable.ic_users else R.drawable.ic_user, stringResource(if (room) R.string.start_moreInRoom else R.string.start_onlyMe), stringResource(R.string.start_roomTitle)) { menu = "room" }
            DropdownMenu(menu == "room", { menu = null }, containerColor = c.background) {
                listOf(false to R.string.start_onlyMe, true to R.string.start_moreInRoom).forEach { (on, label) ->
                    DropdownMenuItem({ Text(stringResource(label), color = c.textPrimary) }, { store.setMoreInRoom(on); menu = null },
                        trailingIcon = { if (on == room) Icon(painterResource(R.drawable.ic_check), null, tint = c.textPrimary, modifier = Modifier.size(18.dp)) })
                }
            }
        }
    }
}

@Composable
private fun StartChip(icon: Int, label: String, title: String, onClick: () -> Unit) {
    val c = LocalPalette.current
    Row(
        Modifier.height(48.dp).padding(vertical = 8.dp).clip(RoundedCornerShape(8.dp)).border(1.dp, c.separator, RoundedCornerShape(8.dp))
            .clickable(onClickLabel = title, onClick = onClick).padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(painterResource(icon), null, tint = c.textPrimary, modifier = Modifier.size(18.dp))
        Text(label, color = c.textPrimary, fontSize = 14.sp)
    }
}

/** The card's 40 dp round icon: a microphone (recorded here) or the computer (from it, or revised there). */
@Composable
private fun CardIcon(content: @Composable () -> Unit) {
    val c = LocalPalette.current
    Box(Modifier.size(40.dp).background(c.background, CircleShape), contentAlignment = Alignment.Center) { content() }
}

/** The recording in progress: outlined, the red dot with its halo, "REC 12:34" and the last words. */
@Composable
private fun LiveCard(store: Store, onClick: () -> Unit) {
    val c = LocalPalette.current
    val live = store.live ?: return
    val last = live.partial.ifEmpty { live.lines.lastOrNull()?.text ?: "" }
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.background).border(2.dp, c.textPrimary, RoundedCornerShape(16.dp))
            .clickable(onClick = onClick).padding(horizontal = 16.dp, vertical = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(40.dp).background(c.fillSubtle, CircleShape), contentAlignment = Alignment.Center) {
            Box(Modifier.size(22.dp).background(c.recordingDot.copy(alpha = 0.22f), CircleShape))
            Box(Modifier.size(12.dp).background(c.recordingDot, CircleShape))
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(live.title, color = c.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                Spacer(Modifier.width(8.dp))
                Text("${stringResource(R.string.android_rec)} ${minuteMark(store.seconds)}", color = c.recordingLabel, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, style = Tabular)
            }
            if (last.isNotEmpty()) {
                Text("…" + last.takeLast(120), color = c.textSecondary, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun MeetingCard(row: MeetingRow, day: Day, onClick: () -> Unit, onLongClick: () -> Unit) {
    val c = LocalPalette.current
    val at = Instant.ofEpochMilli(row.createdAt.toLong()).atZone(ZoneId.systemDefault())
    val time = at.format(DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT))
    val whenText = when (day) {
        Day.Today, Day.Yesterday -> time
        Day.ThisWeek -> at.format(DateTimeFormatter.ofPattern("EEEE")).replaceFirstChar { it.uppercase() } + " · " + time
        Day.Earlier -> at.format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM))
    }
    // After the time: where it came from or what happened to it, then its tags.
    val meta = listOfNotNull(
        whenText,
        when {
            row.fromComputer -> stringResource(R.string.home_fromComputer)
            row.revised -> stringResource(R.string.home_revised)
            else -> null
        },
    ) + row.tags.take(2)
    val computer = row.fromComputer || row.revised
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(c.fillSubtle)
            .combinedClickable(onClick = onClick, onLongClick = onLongClick).padding(horizontal = 16.dp, vertical = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        CardIcon { Icon(painterResource(if (computer) R.drawable.ic_laptop else R.drawable.ic_mic), null, tint = c.textSecondary, modifier = Modifier.size(20.dp)) }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(row.title, color = c.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                Spacer(Modifier.width(8.dp))
                Text("${maxOf(1, (row.duration / 60).toInt())} min", color = c.textSecondary, fontSize = 13.sp, style = Tabular)
            }
            Text(meta.joinToString(" · "), color = c.textSecondary, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            row.lastLine?.takeIf { it.isNotEmpty() }?.let {
                Text(it, color = c.textPrimary, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 2.dp))
            }
        }
    }
}

/**
 * The extended FAB (ANDROID.md): "Grava" in the acid; while recording, "Gravant 12:34" with the
 * level bars on the recording pill, back to the recording.
 */
@Composable
private fun RecordButton(store: Store, onNew: () -> Unit, onOpenLive: () -> Unit) {
    val c = LocalPalette.current
    val live = store.live
    if (live != null) {
        val recording = stringResource(R.string.rec_recording)
        ExtendedFloatingActionButton(
            onClick = onOpenLive,
            shape = RoundedCornerShape(16.dp), containerColor = c.recordingPill, contentColor = c.onRecordingPill,
            icon = { LevelBars({ if (live.paused) 0f else store.level }, c.recordingLevel, count = 3, height = 18.dp) },
            text = {
                Text(recording, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                Spacer(Modifier.width(10.dp))
                Text(minuteMark(store.seconds), fontSize = 15.sp, style = Tabular, modifier = Modifier.clearAndSetSemantics {})
            },
            modifier = Modifier.semantics { contentDescription = recording },
        )
    } else {
        ExtendedFloatingActionButton(
            onClick = { if (store.ready) onNew() },
            shape = RoundedCornerShape(16.dp), containerColor = c.accent, contentColor = c.onAccent,
            icon = { Icon(painterResource(R.drawable.ic_mic), null, modifier = Modifier.size(22.dp)) },
            text = { Text(stringResource(R.string.android_record), fontSize = 15.sp, fontWeight = FontWeight.Medium) },
        )
    }
}
