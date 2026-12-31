use crate::bus::MemoryBus;
use std::collections::{HashMap, VecDeque};
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

pub enum RcClient {}

pub const CONSOLE_GAMEBOY: u32 = 4;
pub const EVENT_ACHIEVEMENT_TRIGGERED: u32 = 1;
pub const EVENT_LEADERBOARD_STARTED: u32 = 2;
pub const EVENT_LEADERBOARD_FAILED: u32 = 3;
pub const EVENT_LEADERBOARD_SUBMITTED: u32 = 4;
pub const EVENT_ACHIEVEMENT_CHALLENGE_INDICATOR_SHOW: u32 = 5;
pub const EVENT_ACHIEVEMENT_CHALLENGE_INDICATOR_HIDE: u32 = 6;
pub const EVENT_ACHIEVEMENT_PROGRESS_INDICATOR_SHOW: u32 = 7;
pub const EVENT_ACHIEVEMENT_PROGRESS_INDICATOR_HIDE: u32 = 8;
pub const EVENT_ACHIEVEMENT_PROGRESS_INDICATOR_UPDATE: u32 = 9;
pub const EVENT_LEADERBOARD_TRACKER_SHOW: u32 = 10;
pub const EVENT_LEADERBOARD_TRACKER_HIDE: u32 = 11;
pub const EVENT_LEADERBOARD_TRACKER_UPDATE: u32 = 12;
pub const EVENT_GAME_COMPLETED: u32 = 15;
pub const EVENT_SERVER_ERROR: u32 = 16;
pub const EVENT_SUBSET_COMPLETED: u32 = 19;

#[repr(C)]
struct RcApiRequest {
    url: *const c_char,
    post_data: *const c_char,
    content_type: *const c_char,
}

#[repr(C)]
struct RcApiServerResponse {
    body: *const c_char,
    body_length: usize,
    http_status_code: i32,
}

#[repr(C)]
struct RcUser {
    display_name: *const c_char,
    username: *const c_char,
    token: *const c_char,
    score: u32,
    score_softcore: u32,
    num_unread_messages: u32,
    avatar_url: *const c_char,
    avatar_last_updated: i64,
}

#[repr(C)]
struct RcGame {
    id: u32,
    console_id: u32,
    title: *const c_char,
    hash: *const c_char,
    badge_name: *const c_char,
    badge_url: *const c_char,
}

#[repr(C)]
struct RcUserGameSummary {
    num_core_achievements: u32,
    num_unofficial_achievements: u32,
    num_unlocked_achievements: u32,
    num_unsupported_achievements: u32,
    points_core: u32,
    points_unlocked: u32,
    beaten_time: i64,
    completed_time: i64,
}

#[repr(C)]
struct RcAchievement {
    title: *const c_char,
    description: *const c_char,
    badge_name: [c_char; 8],
    measured_progress: [c_char; 24],
    measured_percent: f32,
    id: u32,
    points: u32,
    unlock_time: i64,
    state: u8,
    category: u8,
    bucket: u8,
    unlocked: u8,
    rarity: f32,
    rarity_hardcore: f32,
    achievement_type: u8,
    badge_url: *const c_char,
    badge_locked_url: *const c_char,
}

#[repr(C)]
struct RcLeaderboard {
    title: *const c_char,
    description: *const c_char,
    tracker_value: *const c_char,
    id: u32,
    state: u8,
    format: u8,
    lower_is_better: u8,
}

#[repr(C)]
struct RcLeaderboardTracker {
    display: [c_char; 24],
    id: u32,
}

#[repr(C)]
struct RcAchievementBucket {
    achievements: *const *const RcAchievement,
    num_achievements: u32,
    label: *const c_char,
    subset_id: u32,
    bucket_type: u8,
}

#[repr(C)]
struct RcAchievementList {
    buckets: *const RcAchievementBucket,
    num_buckets: u32,
}

#[cfg(windows)]
#[repr(C)]
struct RcRaintegrationMenuItem {
    label: *const c_char,
    id: u32,
    checked: u8,
    enabled: u8,
}

#[cfg(windows)]
#[repr(C)]
struct RcRaintegrationMenu {
    items: *const RcRaintegrationMenuItem,
    num_items: u32,
}

#[cfg(windows)]
#[repr(C)]
struct RcRaintegrationEvent {
    kind: u32,
    menu_item: *const RcRaintegrationMenuItem,
}

#[repr(C)]
struct RcServerError {
    error_message: *const c_char,
    api: *const c_char,
    result: i32,
    related_id: u32,
}

#[repr(C)]
struct RcEvent {
    kind: u32,
    achievement: *const RcAchievement,
    leaderboard: *const RcLeaderboard,
    leaderboard_tracker: *const RcLeaderboardTracker,
    leaderboard_scoreboard: *const c_void,
    server_error: *const RcServerError,
    subset: *const c_void,
}

type ReadMemoryFn = unsafe extern "C" fn(u32, *mut u8, u32, *mut RcClient) -> u32;
type ServerCallbackFn = unsafe extern "C" fn(*const RcApiServerResponse, *mut c_void);
type ServerCallFn =
    unsafe extern "C" fn(*const RcApiRequest, ServerCallbackFn, *mut c_void, *mut RcClient);
type EventHandlerFn = unsafe extern "C" fn(*const RcEvent, *mut RcClient);
type MessageCallbackFn = unsafe extern "C" fn(*const c_char, *const RcClient);
type AsyncCallbackFn =
    unsafe extern "C" fn(i32, *const c_char, *mut RcClient, *mut c_void);
#[cfg(windows)]
type RaintegrationEventHandlerFn =
    unsafe extern "C" fn(*const RcRaintegrationEvent, *mut RcClient);
#[cfg(windows)]
type RaintegrationWriteMemoryFn =
    unsafe extern "C" fn(u32, *mut u8, u32, *mut RcClient);
#[cfg(windows)]
type RaintegrationGetGameNameFn =
    unsafe extern "C" fn(*mut c_char, u32, *mut RcClient);

unsafe extern "C" {
    fn rc_client_create(
        read_memory_function: ReadMemoryFn,
        server_call_function: ServerCallFn,
    ) -> *mut RcClient;
    fn rc_client_destroy(client: *mut RcClient);
    fn rc_client_set_userdata(client: *mut RcClient, userdata: *mut c_void);
    fn rc_client_get_userdata(client: *const RcClient) -> *mut c_void;
    fn rc_client_set_event_handler(client: *mut RcClient, handler: EventHandlerFn);
    fn rc_client_enable_logging(
        client: *mut RcClient,
        level: i32,
        callback: MessageCallbackFn,
    );
    fn rc_client_begin_login_with_password(
        client: *mut RcClient,
        username: *const c_char,
        password: *const c_char,
        callback: AsyncCallbackFn,
        userdata: *mut c_void,
    ) -> *mut c_void;
    fn rc_client_begin_login_with_token(
        client: *mut RcClient,
        username: *const c_char,
        token: *const c_char,
        callback: AsyncCallbackFn,
        userdata: *mut c_void,
    ) -> *mut c_void;
    fn rc_client_logout(client: *mut RcClient);
    fn rc_client_get_user_info(client: *const RcClient) -> *const RcUser;
    fn rc_client_begin_identify_and_load_game(
        client: *mut RcClient,
        console_id: u32,
        file_path: *const c_char,
        data: *const u8,
        data_size: usize,
        callback: AsyncCallbackFn,
        userdata: *mut c_void,
    ) -> *mut c_void;
    fn rc_client_unload_game(client: *mut RcClient);
    fn rc_client_get_game_info(client: *const RcClient) -> *const RcGame;
    fn rc_client_get_user_game_summary(
        client: *const RcClient,
        summary: *mut RcUserGameSummary,
    );
    fn rc_client_create_achievement_list(
        client: *mut RcClient,
        category: i32,
        grouping: i32,
    ) -> *mut RcAchievementList;
    fn rc_client_destroy_achievement_list(list: *mut RcAchievementList);
    fn rc_client_get_rich_presence_message(
        client: *mut RcClient,
        buffer: *mut c_char,
        buffer_size: usize,
    ) -> usize;
    fn rc_client_set_hardcore_enabled(client: *mut RcClient, enabled: i32);
    fn rc_client_progress_size(client: *mut RcClient) -> usize;
    fn rc_client_serialize_progress_sized(
        client: *mut RcClient,
        buffer: *mut u8,
        buffer_size: usize,
    ) -> i32;
    fn rc_client_deserialize_progress_sized(
        client: *mut RcClient,
        serialized: *const u8,
        serialized_size: usize,
    ) -> i32;
    fn rc_client_get_hardcore_enabled(client: *const RcClient) -> i32;
    fn rc_client_can_pause(client: *mut RcClient, frames_remaining: *mut u32) -> i32;
    fn rc_client_reset(client: *mut RcClient);
    fn rc_client_do_frame(client: *mut RcClient);
    fn rc_client_idle(client: *mut RcClient);
}

#[cfg(windows)]
unsafe extern "C" {
    fn rc_client_begin_load_raintegration(
        client: *mut RcClient,
        search_directory: *const u16,
        main_window_handle: *mut c_void,
        client_name: *const c_char,
        client_version: *const c_char,
        callback: AsyncCallbackFn,
        userdata: *mut c_void,
    ) -> *mut c_void;
    fn rc_client_unload_raintegration(client: *mut RcClient);
    fn rc_client_raintegration_get_menu(client: *const RcClient) -> *const RcRaintegrationMenu;
    fn rc_client_raintegration_activate_menu_item(client: *const RcClient, menu_item_id: u32) -> i32;
    fn rc_client_raintegration_set_event_handler(
        client: *mut RcClient,
        handler: RaintegrationEventHandlerFn,
    );
    fn rc_client_raintegration_set_write_memory_function(
        client: *mut RcClient,
        handler: RaintegrationWriteMemoryFn,
    );
    fn rc_client_raintegration_set_get_game_name_function(
        client: *mut RcClient,
        handler: RaintegrationGetGameNameFn,
    );
    fn rc_client_raintegration_set_console_id(client: *mut RcClient, console_id: u32);
    fn rc_client_raintegration_update_main_window_handle(
        client: *mut RcClient,
        main_window_handle: *mut c_void,
    );
}

#[derive(Clone, Debug)]
pub struct RaMenuItem {
    pub id: u32,
    pub label: String,
    pub checked: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub struct RaRaintegrationEvent {
    pub kind: u32,
    pub menu_item: Option<RaMenuItem>,
}

pub const RAINTEGRATION_EVENT_MENUITEM_CHECKED_CHANGED: u32 = 1;
pub const RAINTEGRATION_EVENT_HARDCORE_CHANGED: u32 = 2;
pub const RAINTEGRATION_EVENT_PAUSE: u32 = 3;
pub const RAINTEGRATION_EVENT_MENU_CHANGED: u32 = 4;

#[derive(Clone, Copy, Debug)]
pub enum JobTarget {
    Server(u64),
    Generic(u64),
}

pub struct HttpJob {
    pub target: JobTarget,
    pub url: String,
    pub post_data: Option<String>,
    pub content_type: Option<String>,
    pub user_agent: String,
}

pub struct HttpCompletion {
    pub target: JobTarget,
    pub status: i32,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct RaEvent {
    pub kind: u32,
    pub achievement_id: u32,
    pub achievement_title: String,
    pub achievement_points: u32,
    pub achievement_category: u8,
    pub measured_progress: String,
    pub measured_percent: f32,
    pub leaderboard_id: u32,
    pub leaderboard_title: String,
    pub tracker_id: u32,
    pub tracker_display: String,
    pub error_message: String,
}

#[derive(Clone, Debug)]
pub struct RaAchievementEntry {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub badge_name: String,
    pub badge_url: String,
    pub badge_locked_url: String,
    pub points: u32,
    pub category: u8,
    pub unlocked: bool,
    pub measured_progress: String,
    pub measured_percent: f32,
}

#[derive(Clone, Debug)]
pub struct RaAchievementBucket {
    pub label: String,
    pub bucket_type: u8,
    pub achievements: Vec<RaAchievementEntry>,
}

#[derive(Clone, Debug)]
pub struct RaUserInfo {
    pub display_name: String,
    pub username: String,
    pub token: String,
    pub score: u32,
}

#[derive(Clone, Debug)]
pub struct RaGameInfo {
    pub id: u32,
    pub title: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RaGameSummary {
    pub num_core_achievements: u32,
    pub num_unofficial_achievements: u32,
    pub num_unlocked_achievements: u32,
    pub num_unsupported_achievements: u32,
    pub points_core: u32,
    pub points_unlocked: u32,
}

pub struct RaLoginResult {
    pub success: bool,
    pub token_login: bool,
    pub error: String,
    pub user: Option<RaUserInfo>,
}

pub struct RaLoadResult {
    pub success: bool,
    pub error: String,
    pub game: Option<RaGameInfo>,
    pub summary: RaGameSummary,
}

struct PendingCallback {
    callback: ServerCallbackFn,
    callback_data: *mut c_void,
}

struct RaShared {
    memory: std::cell::UnsafeCell<*const MemoryBus>,
    next_id: AtomicU64,
    pending: Mutex<HashMap<u64, PendingCallback>>,
    events: Mutex<VecDeque<RaEvent>>,
    logs: Mutex<VecDeque<String>>,
    login_results: Mutex<VecDeque<RaLoginResult>>,
    load_results: Mutex<VecDeque<RaLoadResult>>,
    raintegration_events: Mutex<VecDeque<RaRaintegrationEvent>>,
    raintegration_results: Mutex<VecDeque<(bool, String)>>,
    game_name: Mutex<String>,
    user_agent: String,
    jobs: mpsc::Sender<HttpJob>,
    server_completions: Arc<Mutex<VecDeque<HttpCompletion>>>,
    generic_completions: Arc<Mutex<VecDeque<HttpCompletion>>>,
}

unsafe impl Send for RaShared {}
unsafe impl Sync for RaShared {}

fn shared_from_client(client: *const RcClient) -> *mut RaShared {
    unsafe { rc_client_get_userdata(client) as *mut RaShared }
}

fn c_str_to_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    Some(
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned(),
    )
}

fn c_str_to_owned(ptr: *const c_char) -> String {
    c_str_to_string(ptr).unwrap_or_default()
}

fn copy_fixed_str(bytes: &[c_char]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let slice = &bytes[..end];
    let raw: Vec<u8> = slice.iter().map(|&b| b as u8).collect();
    String::from_utf8_lossy(&raw).into_owned()
}

fn copy_achievement(achievement: &RcAchievement) -> RaAchievementEntry {
    RaAchievementEntry {
        id: achievement.id,
        title: c_str_to_owned(achievement.title),
        description: c_str_to_owned(achievement.description),
        badge_name: copy_fixed_str(&achievement.badge_name),
        badge_url: c_str_to_owned(achievement.badge_url),
        badge_locked_url: c_str_to_owned(achievement.badge_locked_url),
        points: achievement.points,
        category: achievement.category,
        unlocked: achievement.unlocked != 0,
        measured_progress: copy_fixed_str(&achievement.measured_progress),
        measured_percent: achievement.measured_percent,
    }
}

unsafe extern "C" fn read_memory_trampoline(
    address: u32,
    buffer: *mut u8,
    num_bytes: u32,
    client: *mut RcClient,
) -> u32 {
    let shared = shared_from_client(client);
    if shared.is_null() || buffer.is_null() {
        return 0;
    }
    let bus = unsafe { *(*shared).memory.get() };
    if bus.is_null() {
        return 0;
    }
    let mut read = 0u32;
    while read < num_bytes {
        let addr = address.wrapping_add(read);
        if addr > 0xFFFF {
            break;
        }
        unsafe {
            *buffer.add(read as usize) = (*bus).ra_peek(addr);
        }
        read += 1;
    }
    read
}

unsafe extern "C" fn server_call_trampoline(
    request: *const RcApiRequest,
    callback: ServerCallbackFn,
    callback_data: *mut c_void,
    client: *mut RcClient,
) {
    let shared = shared_from_client(client);
    if shared.is_null() || request.is_null() {
        return;
    }
    let shared_ref = unsafe { &*shared };
    let url = c_str_to_owned(unsafe { (*request).url });
    let post_data = c_str_to_string(unsafe { (*request).post_data });
    let content_type = c_str_to_string(unsafe { (*request).content_type });
    let id = shared_ref.next_id.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut pending) = shared_ref.pending.lock() {
        pending.insert(
            id,
            PendingCallback {
                callback,
                callback_data,
            },
        );
    }
    let job = HttpJob {
        target: JobTarget::Server(id),
        url,
        post_data,
        content_type,
        user_agent: shared_ref.user_agent.clone(),
    };
    if shared_ref.jobs.send(job).is_err() {
        if let Ok(mut completions) = shared_ref.server_completions.lock() {
            completions.push_back(HttpCompletion {
                target: JobTarget::Server(id),
                status: -2,
                body: b"http worker stopped".to_vec(),
            });
        }
    }
}

unsafe extern "C" fn event_handler_trampoline(event: *const RcEvent, client: *mut RcClient) {
    let shared = shared_from_client(client);
    if shared.is_null() || event.is_null() {
        return;
    }
    let event_ref = unsafe { &*event };
    let mut out = RaEvent {
        kind: event_ref.kind,
        achievement_id: 0,
        achievement_title: String::new(),
        achievement_points: 0,
        achievement_category: 0,
        measured_progress: String::new(),
        measured_percent: 0.0,
        leaderboard_id: 0,
        leaderboard_title: String::new(),
        tracker_id: 0,
        tracker_display: String::new(),
        error_message: String::new(),
    };
    if !event_ref.achievement.is_null() {
        let achievement = unsafe { &*event_ref.achievement };
        out.achievement_id = achievement.id;
        out.achievement_title = c_str_to_owned(achievement.title);
        out.achievement_points = achievement.points;
        out.achievement_category = achievement.category;
        out.measured_progress = copy_fixed_str(&achievement.measured_progress);
        out.measured_percent = achievement.measured_percent;
    }
    if !event_ref.leaderboard.is_null() {
        let leaderboard = unsafe { &*event_ref.leaderboard };
        out.leaderboard_id = leaderboard.id;
        out.leaderboard_title = c_str_to_owned(leaderboard.title);
    }
    if !event_ref.leaderboard_tracker.is_null() {
        let tracker = unsafe { &*event_ref.leaderboard_tracker };
        out.tracker_id = tracker.id;
        out.tracker_display = copy_fixed_str(&tracker.display);
    }
    if !event_ref.server_error.is_null() {
        out.error_message = c_str_to_owned(unsafe { (*event_ref.server_error).error_message });
    }
    if let Ok(mut events) = unsafe { &*shared }.events.lock() {
        events.push_back(out);
        while events.len() > 256 {
            events.pop_front();
        }
    }
}

unsafe extern "C" fn log_trampoline(message: *const c_char, client: *const RcClient) {
    let shared = shared_from_client(client);
    if shared.is_null() {
        return;
    }
    if let Some(text) = c_str_to_string(message) {
        if let Ok(mut logs) = unsafe { &*shared }.logs.lock() {
            logs.push_back(text);
            while logs.len() > 256 {
                logs.pop_front();
            }
        }
    }
}

fn copy_user_info(client: *const RcClient) -> Option<RaUserInfo> {
    let user = unsafe { rc_client_get_user_info(client) };
    if user.is_null() {
        return None;
    }
    let user = unsafe { &*user };
    Some(RaUserInfo {
        display_name: c_str_to_owned(user.display_name),
        username: c_str_to_owned(user.username),
        token: c_str_to_owned(user.token),
        score: user.score,
    })
}

fn copy_game_info(client: *const RcClient) -> Option<RaGameInfo> {
    let game = unsafe { rc_client_get_game_info(client) };
    if game.is_null() {
        return None;
    }
    let game = unsafe { &*game };
    Some(RaGameInfo {
        id: game.id,
        title: c_str_to_owned(game.title),
    })
}

fn copy_game_summary(client: *const RcClient) -> RaGameSummary {
    let mut raw = RcUserGameSummary {
        num_core_achievements: 0,
        num_unofficial_achievements: 0,
        num_unlocked_achievements: 0,
        num_unsupported_achievements: 0,
        points_core: 0,
        points_unlocked: 0,
        beaten_time: 0,
        completed_time: 0,
    };
    unsafe {
        rc_client_get_user_game_summary(client, &mut raw);
    }
    RaGameSummary {
        num_core_achievements: raw.num_core_achievements,
        num_unofficial_achievements: raw.num_unofficial_achievements,
        num_unlocked_achievements: raw.num_unlocked_achievements,
        num_unsupported_achievements: raw.num_unsupported_achievements,
        points_core: raw.points_core,
        points_unlocked: raw.points_unlocked,
    }
}

unsafe extern "C" fn login_callback_trampoline(
    result: i32,
    error_message: *const c_char,
    client: *mut RcClient,
    userdata: *mut c_void,
) {
    let shared = shared_from_client(client);
    if shared.is_null() {
        return;
    }
    let out = RaLoginResult {
        success: result == 0,
        token_login: !userdata.is_null(),
        error: c_str_to_owned(error_message),
        user: copy_user_info(client),
    };
    if let Ok(mut results) = unsafe { &*shared }.login_results.lock() {
        results.push_back(out);
    }
}

unsafe extern "C" fn load_game_callback_trampoline(
    result: i32,
    error_message: *const c_char,
    client: *mut RcClient,
    _userdata: *mut c_void,
) {
    let shared = shared_from_client(client);
    if shared.is_null() {
        return;
    }
    let out = RaLoadResult {
        success: result == 0,
        error: c_str_to_owned(error_message),
        game: copy_game_info(client),
        summary: copy_game_summary(client),
    };
    if let Ok(mut results) = unsafe { &*shared }.load_results.lock() {
        results.push_back(out);
    }
}

#[cfg(windows)]
fn copy_menu_item(item: &RcRaintegrationMenuItem) -> RaMenuItem {
    RaMenuItem {
        id: item.id,
        label: c_str_to_owned(item.label),
        checked: item.checked != 0,
        enabled: item.enabled != 0,
    }
}

#[cfg(windows)]
unsafe extern "C" fn raintegration_event_trampoline(
    event: *const RcRaintegrationEvent,
    client: *mut RcClient,
) {
    let shared = shared_from_client(client);
    if shared.is_null() || event.is_null() {
        return;
    }
    let event_ref = unsafe { &*event };
    let menu_item = if event_ref.menu_item.is_null() {
        None
    } else {
        Some(copy_menu_item(unsafe { &*event_ref.menu_item }))
    };
    if let Ok(mut events) = unsafe { &*shared }.raintegration_events.lock() {
        events.push_back(RaRaintegrationEvent {
            kind: event_ref.kind,
            menu_item,
        });
        while events.len() > 64 {
            events.pop_front();
        }
    }
}

#[cfg(windows)]
unsafe extern "C" fn raintegration_write_trampoline(
    address: u32,
    buffer: *mut u8,
    num_bytes: u32,
    client: *mut RcClient,
) {
    let shared = shared_from_client(client);
    if shared.is_null() || buffer.is_null() {
        return;
    }
    let bus = unsafe { *(*shared).memory.get() as *mut MemoryBus };
    if bus.is_null() {
        return;
    }
    for i in 0..num_bytes {
        let addr = address.wrapping_add(i);
        if addr > 0xFFFF {
            break;
        }
        let value = unsafe { *buffer.add(i as usize) };
        unsafe {
            (*bus).cheat_write(addr as u16, value);
        }
    }
}

#[cfg(windows)]
unsafe extern "C" fn raintegration_get_game_name_trampoline(
    buffer: *mut c_char,
    buffer_size: u32,
    client: *mut RcClient,
) {
    let shared = shared_from_client(client);
    if shared.is_null() || buffer.is_null() || buffer_size == 0 {
        return;
    }
    let name = unsafe { &*shared }
        .game_name
        .lock()
        .map(|name| name.clone())
        .unwrap_or_default();
    let bytes = name.as_bytes();
    let count = bytes.len().min(buffer_size as usize - 1);
    for (i, &byte) in bytes[..count].iter().enumerate() {
        unsafe {
            *buffer.add(i) = byte as c_char;
        }
    }
    unsafe {
        *buffer.add(count) = 0;
    }
}

#[cfg(windows)]
unsafe extern "C" fn raintegration_load_callback_trampoline(
    result: i32,
    error_message: *const c_char,
    client: *mut RcClient,
    _userdata: *mut c_void,
) {
    let shared = shared_from_client(client);
    if shared.is_null() {
        return;
    }
    if let Ok(mut results) = unsafe { &*shared }.raintegration_results.lock() {
        results.push_back((result == 0, c_str_to_owned(error_message)));
    }
}

fn perform_http(agent: &ureq::Agent, job: &HttpJob) -> HttpCompletion {
    let result = if let Some(post_data) = &job.post_data {
        let mut request = agent
            .post(&job.url)
            .header("User-Agent", &job.user_agent);
        let content_type = job
            .content_type
            .as_deref()
            .unwrap_or("application/x-www-form-urlencoded");
        request = request.header("Content-Type", content_type);
        request.send(post_data.as_str())
    } else {
        agent
            .get(&job.url)
            .header("User-Agent", &job.user_agent)
            .call()
    };
    match result {
        Ok(mut response) => {
            let status = response.status().as_u16() as i32;
            let body = response.body_mut().read_to_vec().unwrap_or_default();
            HttpCompletion {
                target: job.target,
                status,
                body,
            }
        }
        Err(error) => HttpCompletion {
            target: job.target,
            status: -2,
            body: error.to_string().into_bytes(),
        },
    }
}

pub struct RaClient {
    ptr: NonNull<RcClient>,
    shared: Box<RaShared>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl RaClient {
    pub fn new() -> Option<Self> {
        let (job_tx, job_rx) = mpsc::channel::<HttpJob>();
        let server_completions = Arc::new(Mutex::new(VecDeque::new()));
        let generic_completions = Arc::new(Mutex::new(VecDeque::new()));
        let worker_server = Arc::clone(&server_completions);
        let worker_generic = Arc::clone(&generic_completions);
        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(30)))
                .http_status_as_error(false)
                .tls_config(
                    ureq::tls::TlsConfig::builder()
                        .provider(ureq::tls::TlsProvider::NativeTls)
                        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                        .build(),
                )
                .build(),
        );
        let worker = std::thread::spawn(move || {
            while let Ok(job) = job_rx.recv() {
                let completion = perform_http(&agent, &job);
                let queue = match job.target {
                    JobTarget::Server(_) => &worker_server,
                    JobTarget::Generic(_) => &worker_generic,
                };
                if let Ok(mut queue) = queue.lock() {
                    queue.push_back(completion);
                }
            }
        });
        let os = match std::env::consts::OS {
            "windows" => "Windows",
            "macos" => "macOS",
            "linux" => "Linux",
            other => other,
        };
        let shared = Box::new(RaShared {
            memory: std::cell::UnsafeCell::new(std::ptr::null()),
            next_id: AtomicU64::new(1),
            pending: Mutex::new(HashMap::new()),
            events: Mutex::new(VecDeque::new()),
            logs: Mutex::new(VecDeque::new()),
            login_results: Mutex::new(VecDeque::new()),
            load_results: Mutex::new(VecDeque::new()),
            raintegration_events: Mutex::new(VecDeque::new()),
            raintegration_results: Mutex::new(VecDeque::new()),
            game_name: Mutex::new(String::new()),
            user_agent: format!("AccuGB/{} ({})", env!("CARGO_PKG_VERSION"), os),
            jobs: job_tx,
            server_completions,
            generic_completions,
        });
        let ptr = NonNull::new(unsafe {
            rc_client_create(read_memory_trampoline, server_call_trampoline)
        })?;
        unsafe {
            rc_client_set_userdata(
                ptr.as_ptr(),
                &*shared as *const RaShared as *mut c_void,
            );
            rc_client_set_event_handler(ptr.as_ptr(), event_handler_trampoline);
            rc_client_enable_logging(ptr.as_ptr(), 4, log_trampoline);
            rc_client_set_hardcore_enabled(ptr.as_ptr(), 0);
            #[cfg(windows)]
            {
                rc_client_raintegration_set_event_handler(
                    ptr.as_ptr(),
                    raintegration_event_trampoline,
                );
                rc_client_raintegration_set_write_memory_function(
                    ptr.as_ptr(),
                    raintegration_write_trampoline,
                );
                rc_client_raintegration_set_get_game_name_function(
                    ptr.as_ptr(),
                    raintegration_get_game_name_trampoline,
                );
            }
        }
        Some(Self {
            ptr,
            shared,
            worker: Some(worker),
        })
    }

    pub fn set_memory_source(&self, bus: *const MemoryBus) {
        unsafe {
            *self.shared.memory.get() = bus;
        }
    }

    pub fn client_ptr(&self) -> *mut RcClient {
        self.ptr.as_ptr()
    }

    pub fn user_agent(&self) -> &str {
        &self.shared.user_agent
    }

    pub fn begin_login_with_password(&self, username: &str, password: &str) {
        let username = CString::new(username).unwrap_or_default();
        let password = CString::new(password).unwrap_or_default();
        unsafe {
            rc_client_begin_login_with_password(
                self.ptr.as_ptr(),
                username.as_ptr(),
                password.as_ptr(),
                login_callback_trampoline,
                std::ptr::null_mut(),
            );
        }
    }

    pub fn begin_login_with_token(&self, username: &str, token: &str) {
        let username = CString::new(username).unwrap_or_default();
        let token = CString::new(token).unwrap_or_default();
        unsafe {
            rc_client_begin_login_with_token(
                self.ptr.as_ptr(),
                username.as_ptr(),
                token.as_ptr(),
                login_callback_trampoline,
                1 as *mut c_void,
            );
        }
    }

    pub fn logout(&self) {
        unsafe {
            rc_client_logout(self.ptr.as_ptr());
        }
    }

    pub fn user_info(&self) -> Option<RaUserInfo> {
        copy_user_info(self.ptr.as_ptr())
    }

    pub fn logged_in(&self) -> bool {
        unsafe { !rc_client_get_user_info(self.ptr.as_ptr()).is_null() }
    }

    pub fn set_hardcore_enabled(&self, enabled: bool) {
        unsafe {
            rc_client_set_hardcore_enabled(self.ptr.as_ptr(), i32::from(enabled));
        }
    }

    pub fn can_pause(&self) -> bool {
        let mut frames_remaining: u32 = 0;
        unsafe {
            rc_client_can_pause(self.ptr.as_ptr(), &mut frames_remaining) != 0
        }
    }

    pub fn reset(&self) {
        unsafe {
            rc_client_reset(self.ptr.as_ptr());
        }
    }

    pub fn hardcore_enabled(&self) -> bool {
        unsafe { rc_client_get_hardcore_enabled(self.ptr.as_ptr()) != 0 }
    }

    pub fn set_game_name(&self, name: &str) {
        if let Ok(mut slot) = self.shared.game_name.lock() {
            *slot = name.to_owned();
        }
    }

    #[cfg(windows)]
    pub fn begin_load_raintegration(
        &self,
        search_directory: &std::path::Path,
        main_window_handle: *mut c_void,
    ) {
        use std::os::windows::ffi::OsStrExt;
        let mut wide: Vec<u16> = search_directory
            .as_os_str()
            .encode_wide()
            .collect();
        wide.push(0);
        let version = CString::new(env!("CARGO_PKG_VERSION")).unwrap_or_default();
        unsafe {
            rc_client_raintegration_set_console_id(self.ptr.as_ptr(), CONSOLE_GAMEBOY);
            rc_client_begin_load_raintegration(
                self.ptr.as_ptr(),
                wide.as_ptr(),
                main_window_handle,
                b"AccuGB\0".as_ptr() as *const c_char,
                version.as_ptr(),
                raintegration_load_callback_trampoline,
                std::ptr::null_mut(),
            );
        }
    }

    #[cfg(windows)]
    pub fn unload_raintegration(&self) {
        unsafe {
            rc_client_unload_raintegration(self.ptr.as_ptr());
        }
    }

    #[cfg(windows)]
    pub fn update_raintegration_window_handle(&self, main_window_handle: *mut c_void) {
        unsafe {
            rc_client_raintegration_update_main_window_handle(
                self.ptr.as_ptr(),
                main_window_handle,
            );
        }
    }

    #[cfg(windows)]
    pub fn raintegration_menu(&self) -> Vec<RaMenuItem> {
        let menu = unsafe { rc_client_raintegration_get_menu(self.ptr.as_ptr()) };
        if menu.is_null() {
            return Vec::new();
        }
        let mut items = Vec::new();
        unsafe {
            let raw = &*menu;
            if !raw.items.is_null() {
                for i in 0..raw.num_items as usize {
                    items.push(copy_menu_item(&*raw.items.add(i)));
                }
            }
        }
        items
    }

    #[cfg(windows)]
    pub fn activate_raintegration_menu_item(&self, menu_item_id: u32) -> bool {
        unsafe {
            rc_client_raintegration_activate_menu_item(self.ptr.as_ptr(), menu_item_id) != 0
        }
    }

    pub fn take_raintegration_events(&self) -> Vec<RaRaintegrationEvent> {
        match self.shared.raintegration_events.lock() {
            Ok(mut events) => events.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn take_raintegration_results(&self) -> Vec<(bool, String)> {
        match self.shared.raintegration_results.lock() {
            Ok(mut results) => results.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn begin_load_game(&self, data: &[u8]) {
        unsafe {
            rc_client_begin_identify_and_load_game(
                self.ptr.as_ptr(),
                CONSOLE_GAMEBOY,
                std::ptr::null(),
                data.as_ptr(),
                data.len(),
                load_game_callback_trampoline,
                std::ptr::null_mut(),
            );
        }
    }

    pub fn unload_game(&self) {
        unsafe {
            rc_client_unload_game(self.ptr.as_ptr());
        }
    }

    pub fn game_loaded(&self) -> bool {
        copy_game_info(self.ptr.as_ptr()).map_or(false, |game| game.id != 0)
    }

    pub fn game_info(&self) -> Option<RaGameInfo> {
        let game = copy_game_info(self.ptr.as_ptr())?;
        if game.id == 0 {
            None
        } else {
            Some(game)
        }
    }

    pub fn game_summary(&self) -> RaGameSummary {
        copy_game_summary(self.ptr.as_ptr())
    }

    pub fn achievement_list(&self, include_unofficial: bool) -> Vec<RaAchievementBucket> {
        let category: i32 = if include_unofficial { 3 } else { 1 };
        let list = unsafe {
            rc_client_create_achievement_list(self.ptr.as_ptr(), category, 1)
        };
        if list.is_null() {
            return Vec::new();
        }
        let mut buckets = Vec::new();
        unsafe {
            let raw = &*list;
            for i in 0..raw.num_buckets as usize {
                let bucket = &*raw.buckets.add(i);
                let mut achievements = Vec::new();
                if !bucket.achievements.is_null() {
                    for j in 0..bucket.num_achievements as usize {
                        let entry_ptr = *bucket.achievements.add(j);
                        if !entry_ptr.is_null() {
                            achievements.push(copy_achievement(&*entry_ptr));
                        }
                    }
                }
                buckets.push(RaAchievementBucket {
                    label: c_str_to_owned(bucket.label),
                    bucket_type: bucket.bucket_type,
                    achievements,
                });
            }
            rc_client_destroy_achievement_list(list);
        }
        buckets
    }

    pub fn rich_presence(&self) -> String {
        let mut buffer = vec![0 as c_char; 256];
        let len = unsafe {
            rc_client_get_rich_presence_message(
                self.ptr.as_ptr(),
                buffer.as_mut_ptr(),
                buffer.len(),
            )
        };
        let end = len.min(buffer.len());
        copy_fixed_str(&buffer[..end])
    }

    pub fn do_frame(&self) {
        unsafe {
            rc_client_do_frame(self.ptr.as_ptr());
        }
    }

    pub fn idle(&self) {
        unsafe {
            rc_client_idle(self.ptr.as_ptr());
        }
    }

    pub fn serialize_progress(&self) -> Option<Vec<u8>> {
        let size = unsafe { rc_client_progress_size(self.ptr.as_ptr()) };
        if size == 0 {
            return None;
        }
        let mut buffer = vec![0u8; size];
        let result = unsafe {
            rc_client_serialize_progress_sized(
                self.ptr.as_ptr(),
                buffer.as_mut_ptr(),
                size,
            )
        };
        if result == 0 {
            Some(buffer)
        } else {
            None
        }
    }

    pub fn deserialize_progress(&self, data: Option<&[u8]>) -> bool {
        let result = unsafe {
            match data {
                Some(bytes) if !bytes.is_empty() => rc_client_deserialize_progress_sized(
                    self.ptr.as_ptr(),
                    bytes.as_ptr(),
                    bytes.len(),
                ),
                _ => rc_client_deserialize_progress_sized(
                    self.ptr.as_ptr(),
                    std::ptr::null(),
                    0,
                ),
            }
        };
        result == 0
    }

    pub fn enqueue_http(&self, job: HttpJob) {
        let _ = self.shared.jobs.send(job);
    }

    pub fn next_generic_id(&self) -> u64 {
        self.shared.next_id.fetch_add(1, Ordering::Relaxed)
    }

    pub fn take_generic_completions(&self) -> Vec<HttpCompletion> {
        match self.shared.generic_completions.lock() {
            Ok(mut queue) => queue.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn take_events(&self) -> Vec<RaEvent> {
        match self.shared.events.lock() {
            Ok(mut events) => events.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn take_logs(&self) -> Vec<String> {
        match self.shared.logs.lock() {
            Ok(mut logs) => logs.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn take_login_results(&self) -> Vec<RaLoginResult> {
        match self.shared.login_results.lock() {
            Ok(mut results) => results.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn take_load_results(&self) -> Vec<RaLoadResult> {
        match self.shared.load_results.lock() {
            Ok(mut results) => results.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn dispatch_http_completions(&self) {
        let completions: Vec<HttpCompletion> = match self.shared.server_completions.lock() {
            Ok(mut queue) => queue.drain(..).collect(),
            Err(_) => Vec::new(),
        };
        for completion in completions {
            let JobTarget::Server(id) = completion.target else {
                continue;
            };
            let pending = match self.shared.pending.lock() {
                Ok(mut pending) => pending.remove(&id),
                Err(_) => None,
            };
            let Some(pending) = pending else {
                continue;
            };
            let response = RcApiServerResponse {
                body: completion.body.as_ptr() as *const c_char,
                body_length: completion.body.len(),
                http_status_code: completion.status,
            };
            unsafe {
                (pending.callback)(&response, pending.callback_data);
            }
        }
    }
}

impl Drop for RaClient {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            rc_client_unload_raintegration(self.ptr.as_ptr());
        }
        unsafe {
            rc_client_destroy(self.ptr.as_ptr());
        }
        let shared_jobs = std::mem::replace(
            &mut self.shared.jobs,
            mpsc::channel::<HttpJob>().0,
        );
        drop(shared_jobs);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
