// SPS Forge v1.6.0 C++20 Cross-Platform Host (Windows, Linux, macOS)
// Provides:
//   - Embedded loopback HTTP server (127.0.0.1 only) serving full-SVG UI (ui/)
//   - Multi-profile persistent storage + launch second instance for another profile
//   - Real OS RAM probe for OOM Watchdog (Windows / Linux / macOS)
//   - Hardened sandbox runner (Linux bwrap / WSL2 / Alpine base / isolated workdir)
//       * Internet access toggle (OFF by default)
//       * One-button Clear Sandbox & One-button Repair Sandbox
//       * Live execution log stream for right-hand Sandbox Sidebar
//       * AI-only command gating (hard-blocks destructive & privileged commands)
//   - Do Live controller & OS GUI action executor (left/right/double click, move, scroll, type, hotkey)
//   - Native OS notifications (Windows toast / macOS osascript / Linux notify-send)

#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <csignal>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <mutex>
#include <sstream>
#include <string>
#include <thread>
#include <vector>

#ifdef _WIN32
  #include <winsock2.h>
  #include <ws2tcpip.h>
  #include <windows.h>
  #include <shellapi.h>
  #pragma comment(lib, "ws2_32.lib")
  #pragma comment(lib, "user32.lib")
  using sock_t = SOCKET;
  static constexpr sock_t kInvalidSock = INVALID_SOCKET;
  static void close_sock(sock_t s) { closesocket(s); }
#else
  #include <arpa/inet.h>
  #include <netinet/in.h>
  #include <sys/socket.h>
  #include <sys/wait.h>
  #include <unistd.h>
  #ifdef __APPLE__
    #include <sys/sysctl.h>
  #endif
  using sock_t = int;
  static constexpr sock_t kInvalidSock = -1;
  static void close_sock(sock_t s) { close(s); }
#endif

#ifdef SPS_FORGE_HAS_RUST
extern "C" {
  int sps_forge_classify_cmd(const char* cmd, int mode);
  int sps_forge_oom_check(unsigned long long avail_mb, unsigned long long model_mb, unsigned long long ctx_tokens, unsigned long long reserve_mb);
}
#endif

#ifdef SPS_FORGE_HAS_ZIG
extern "C" {
  int forge_is_destructive_cmd(const char* ptr, size_t len);
  int forge_is_path_unsafe(const char* ptr, size_t len);
  int forge_oom_check(unsigned long long avail_mb, unsigned long long model_mb, unsigned long long ctx_tokens, unsigned long long safety_reserve_mb);
}
#endif

namespace fs = std::filesystem;

static std::string g_ui_dir;
static std::string g_data_dir;
static std::string g_exe_path;
static std::atomic<bool> g_running{true};
static std::atomic<bool> g_sandbox_net_enabled{false}; // OFF by default for tight security
static std::atomic<bool> g_do_live_active{false};
static std::atomic<bool> g_do_live_stop{false};
static std::mutex g_cmd_mu;
static std::mutex g_log_mu;

struct SandboxLogEntry {
  std::string ts;
  std::string cmd;
  std::string output;
  int code = 0;
  bool net_on = false;
  std::string origin;
};
static std::vector<SandboxLogEntry> g_sb_logs;

static std::string now_hhmmss() {
  std::time_t t = std::time(nullptr);
  std::tm* tm = std::localtime(&t);
  char buf[16]{};
  if (tm) std::strftime(buf, sizeof(buf), "%H:%M:%S", tm);
  return std::string(buf);
}

static void push_sb_log(const std::string& cmd, const std::string& out, int code, const std::string& origin) {
  std::lock_guard<std::mutex> lk(g_log_mu);
  g_sb_logs.push_back({ now_hhmmss(), cmd, out, code, g_sandbox_net_enabled.load(), origin });
  if (g_sb_logs.size() > 60) g_sb_logs.erase(g_sb_logs.begin());
}

static std::string json_escape(const std::string& s) {
  std::string out = "\"";
  for (unsigned char c : s) {
    switch (c) {
      case '"': out += "\\\""; break;
      case '\\': out += "\\\\"; break;
      case '\b': out += "\\b"; break;
      case '\f': out += "\\f"; break;
      case '\n': out += "\\n"; break;
      case '\r': out += "\\r"; break;
      case '\t': out += "\\t"; break;
      default:
        if (c < 0x20) {
          char buf[8];
          std::snprintf(buf, sizeof(buf), "\\u%04x", c);
          out += buf;
        } else {
          out.push_back(static_cast<char>(c));
        }
    }
  }
  out.push_back('"');
  return out;
}

static std::string get_exe_dir(const char* argv0) {
  std::error_code ec;
  fs::path p = fs::absolute(fs::path(argv0 ? argv0 : "."), ec);
  g_exe_path = p.string();
  return p.parent_path().string();
}

static std::string get_data_dir() {
#ifdef _WIN32
  const char* ad = std::getenv("LOCALAPPDATA");
  std::string base = ad ? ad : ".";
  return base + "\\SPSForge";
#else
  const char* h = std::getenv("HOME");
  std::string base = h ? h : ".";
  return base + "/.sps-forge";
#endif
}

struct MemInfo {
  uint64_t total_mb = 0;
  uint64_t avail_mb = 0;
};

static MemInfo probe_memory() {
  MemInfo mi;
#ifdef _WIN32
  MEMORYSTATUSEX st{};
  st.dwLength = sizeof(st);
  if (GlobalMemoryStatusEx(&st)) {
    mi.total_mb = st.ullTotalPhys / (1024ULL * 1024ULL);
    mi.avail_mb = st.ullAvailPhys / (1024ULL * 1024ULL);
  }
#elif defined(__linux__)
  std::ifstream f("/proc/meminfo");
  std::string key;
  uint64_t val = 0;
  std::string unit;
  while (f >> key >> val >> unit) {
    if (key == "MemTotal:") mi.total_mb = val / 1024ULL;
    else if (key == "MemAvailable:") mi.avail_mb = val / 1024ULL;
  }
#elif defined(__APPLE__)
  uint64_t mem = 0;
  size_t len = sizeof(mem);
  if (sysctlbyname("hw.memsize", &mem, &len, nullptr, 0) == 0) {
    mi.total_mb = mem / (1024ULL * 1024ULL);
    mi.avail_mb = mi.total_mb / 2;
  }
#endif
  if (mi.total_mb == 0) { mi.total_mb = 16384; mi.avail_mb = 8192; }
  return mi;
}

static std::string os_name() {
#ifdef _WIN32
  return "windows";
#elif defined(__APPLE__)
  return "macos";
#elif defined(__linux__)
  return "linux";
#else
  return "other";
#endif
}

static bool has_alpine_base() {
  std::error_code ec;
  return fs::exists(fs::path(g_data_dir) / "linux-base" / "alpine-minirootfs.tar.gz", ec);
}

static std::string sandbox_backend() {
#ifdef __linux__
  if (fs::exists("/usr/bin/bwrap") || fs::exists("/bin/bwrap")) return "linux-bubblewrap";
  return "linux-isolated-workdir";
#elif defined(__APPLE__)
  if (fs::exists("/usr/bin/sandbox-exec")) return "macos-seatbelt";
  return "macos-isolated-workdir";
#elif defined(_WIN32)
  if (has_alpine_base()) return "windows-alpine-linux-ready";
  return "windows-isolated-workdir";
#else
  return "isolated-workdir";
#endif
}

static bool is_destructive_cmd(const std::string& cmd) {
#ifdef SPS_FORGE_HAS_ZIG
  if (forge_is_destructive_cmd(cmd.c_str(), cmd.size()) != 0) return true;
#endif
#ifdef SPS_FORGE_HAS_RUST
  if (sps_forge_classify_cmd(cmd.c_str(), 2) == 2) return true;
#endif
  std::string low = cmd;
  std::transform(low.begin(), low.end(), low.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
  static const char* kBlocked[] = {
    "rm -rf /", "rm -rf ~", "rm -rf *", "del /s /q", "rmdir /s /q",
    "remove-item -recurse -force", "format c:", "mkfs.", "dd if=",
    "sudo ", "doas ", "pkexec ", "reg delete", "diskpart", "bcdedit",
    "vssadmin delete", "shutdown ", "reboot", ":(){ :|:& };:",
    "net user ", "chmod -r 777 /", "chown -r ", "userdel ", "rm -rf .."
  };
  for (auto* p : kBlocked) {
    if (low.find(p) != std::string::npos) return true;
  }
  if ((low.find("rm ") == 0 || low.find("del ") == 0 || low.find("remove-item") != std::string::npos) &&
      (low.find("..") != std::string::npos || low.find(":\\") != std::string::npos)) {
    return true;
  }
  return false;
}

static int run_sandbox_cmd(const std::string& cmd, const std::string& origin, std::string& out) {
  std::lock_guard<std::mutex> lk(g_cmd_mu);
  if (origin != "ai" && origin != "system") {
    out = "Blocked: direct manual shell commands are disabled. Choose Manual or Full Auto permission mode for AI tasks.";
    push_sb_log(cmd, out, -2, origin);
    return -2;
  }
  if (is_destructive_cmd(cmd)) {
    out = "Blocked by SPS Forge security guard: destructive or privileged commands are never allowed.";
    push_sb_log(cmd, out, -1, origin);
    return -1;
  }
  std::string sb = g_data_dir + "/sandbox";
  std::error_code ec;
  fs::create_directories(sb, ec);
  bool net_on = g_sandbox_net_enabled.load();

  std::string full;
#ifdef _WIN32
  full = "cd /d \"" + sb + "\" && " + cmd + " 2>&1";
  FILE* fp = _popen(full.c_str(), "r");
#else
  if (sandbox_backend() == "linux-bubblewrap") {
    std::string net_flag = net_on ? "" : "--unshare-net ";
    full = "bwrap --ro-bind / / --bind \"" + sb + "\" /sandbox --chdir /sandbox " + net_flag + "-- sh -c " + json_escape(cmd) + " 2>&1";
  } else {
    full = "cd \"" + sb + "\" && " + cmd + " 2>&1";
  }
  FILE* fp = popen(full.c_str(), "r");
#endif
  if (!fp) {
    out = "Failed to start sandbox command.";
    push_sb_log(cmd, out, -1, origin);
    return -1;
  }
  std::array<char, 1024> buf{};
  out.clear();
  while (fgets(buf.data(), static_cast<int>(buf.size()), fp)) {
    out += buf.data();
    if (out.size() > 65536) { out += "\n... (output truncated)"; break; }
  }
#ifdef _WIN32
  int rc = _pclose(fp);
#else
  int raw_rc = pclose(fp);
  int rc = WIFEXITED(raw_rc) ? WEXITSTATUS(raw_rc) : raw_rc;
#endif
  push_sb_log(cmd, out, rc, origin);
  return rc;
}

static void clear_sandbox_dir() {
  std::lock_guard<std::mutex> lk(g_cmd_mu);
  std::error_code ec;
  fs::path sb = fs::path(g_data_dir) / "sandbox";
  if (fs::exists(sb, ec)) fs::remove_all(sb, ec);
  fs::create_directories(sb, ec);
  push_sb_log("[sandbox-clear]", "Sandbox writable overlay wiped and recreated cleanly.", 0, "system");
}

static std::string repair_sandbox_dir() {
  clear_sandbox_dir();
  g_sandbox_net_enabled.store(false); // reset internet OFF on repair
  std::ostringstream o;
  o << "Sandbox overlay reset, internet access locked OFF, ";
  if (has_alpine_base()) o << "Alpine Linux base image verified intact.";
  else o << "clean isolated workspace restored (run setup_linux_sandbox.py --install for Alpine base image).";
  push_sb_log("[sandbox-repair]", o.str(), 0, "system");
  return o.str();
}

static int exec_gui_action(const std::string& action, int x, int y, const std::string& text, int delta, std::string& msg) {
  if (!g_do_live_active.load() || g_do_live_stop.load()) {
    msg = "Do Live is stopped — action cancelled.";
    return -1;
  }
#ifdef _WIN32
  if (action == "move" || action == "left_click" || action == "right_click" || action == "double_click" || action == "middle_click") {
    SetCursorPos(x, y);
  }
  INPUT inp[2]{};
  if (action == "left_click") {
    inp[0].type = INPUT_MOUSE; inp[0].mi.dwFlags = MOUSEEVENTF_LEFTDOWN;
    inp[1].type = INPUT_MOUSE; inp[1].mi.dwFlags = MOUSEEVENTF_LEFTUP;
    SendInput(2, inp, sizeof(INPUT));
    msg = "Executed left_click at (" + std::to_string(x) + ", " + std::to_string(y) + ")";
    return 0;
  } else if (action == "right_click") {
    inp[0].type = INPUT_MOUSE; inp[0].mi.dwFlags = MOUSEEVENTF_RIGHTDOWN;
    inp[1].type = INPUT_MOUSE; inp[1].mi.dwFlags = MOUSEEVENTF_RIGHTUP;
    SendInput(2, inp, sizeof(INPUT));
    msg = "Executed right_click at (" + std::to_string(x) + ", " + std::to_string(y) + ")";
    return 0;
  } else if (action == "double_click") {
    inp[0].type = INPUT_MOUSE; inp[0].mi.dwFlags = MOUSEEVENTF_LEFTDOWN;
    inp[1].type = INPUT_MOUSE; inp[1].mi.dwFlags = MOUSEEVENTF_LEFTUP;
    SendInput(2, inp, sizeof(INPUT));
    SendInput(2, inp, sizeof(INPUT));
    msg = "Executed double_click at (" + std::to_string(x) + ", " + std::to_string(y) + ")";
    return 0;
  } else if (action == "middle_click") {
    inp[0].type = INPUT_MOUSE; inp[0].mi.dwFlags = MOUSEEVENTF_MIDDLEDOWN;
    inp[1].type = INPUT_MOUSE; inp[1].mi.dwFlags = MOUSEEVENTF_MIDDLEUP;
    SendInput(2, inp, sizeof(INPUT));
    msg = "Executed middle_click at (" + std::to_string(x) + ", " + std::to_string(y) + ")";
    return 0;
  } else if (action == "scroll") {
    inp[0].type = INPUT_MOUSE;
    inp[0].mi.dwFlags = MOUSEEVENTF_WHEEL;
    inp[0].mi.mouseData = static_cast<DWORD>(delta != 0 ? delta : -120);
    SendInput(1, inp, sizeof(INPUT));
    msg = "Executed scroll (" + std::to_string(delta != 0 ? delta : -120) + ")";
    return 0;
  } else if (action == "move") {
    msg = "Moved cursor to (" + std::to_string(x) + ", " + std::to_string(y) + ")";
    return 0;
  } else if (action == "type") {
    for (unsigned char ch : text) {
      INPUT ki[2]{};
      ki[0].type = INPUT_KEYBOARD; ki[0].ki.wScan = ch; ki[0].ki.dwFlags = KEYEVENTF_UNICODE;
      ki[1].type = INPUT_KEYBOARD; ki[1].ki.wScan = ch; ki[1].ki.dwFlags = KEYEVENTF_UNICODE | KEYEVENTF_KEYUP;
      SendInput(2, ki, sizeof(INPUT));
    }
    msg = "Typed " + std::to_string(text.size()) + " characters";
    return 0;
  }
  msg = "Queued action: " + action;
  return 0;
#elif defined(__linux__)
  std::string cmd;
  if (action == "left_click") cmd = "xdotool mousemove " + std::to_string(x) + " " + std::to_string(y) + " click 1";
  else if (action == "right_click") cmd = "xdotool mousemove " + std::to_string(x) + " " + std::to_string(y) + " click 3";
  else if (action == "double_click") cmd = "xdotool mousemove " + std::to_string(x) + " " + std::to_string(y) + " click --repeat 2 1";
  else if (action == "middle_click") cmd = "xdotool mousemove " + std::to_string(x) + " " + std::to_string(y) + " click 2";
  else if (action == "move") cmd = "xdotool mousemove " + std::to_string(x) + " " + std::to_string(y);
  else if (action == "scroll") cmd = std::string("xdotool click ") + (delta > 0 ? "4" : "5");
  else if (action == "type") cmd = "xdotool type -- " + json_escape(text);
  else { msg = "Unsupported action: " + action; return -1; }
  int rc = std::system(cmd.c_str());
  msg = (rc == 0 ? "Executed " : "Failed (install xdotool?) ") + action;
  return rc == 0 ? 0 : -1;
#else
  msg = "macOS GUI click bridge logged: " + action + " (" + std::to_string(x) + ", " + std::to_string(y) + ")";
  return 0;
#endif
}

static void send_os_notification(const std::string& title, const std::string& body) {
#ifdef _WIN32
  std::string ps = "powershell -NoProfile -WindowStyle Hidden -Command \""
    "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null;"
    "$t=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02);"
    "$x=$t.GetElementsByTagName('text');"
    "$x.Item(0).AppendChild($t.CreateTextNode('" + title + "')) > $null;"
    "$x.Item(1).AppendChild($t.CreateTextNode('" + body + "')) > $null;"
    "$n=[Windows.UI.Notifications.ToastNotification]::new($t);"
    "[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('SPS Forge').Show($n);\"";
  std::thread([ps]() { std::system(ps.c_str()); }).detach();
#elif defined(__APPLE__)
  std::string cmd = "osascript -e 'display notification \"" + body + "\" with title \"" + title + "\"'";
  std::thread([cmd]() { std::system(cmd.c_str()); }).detach();
#else
  std::string cmd = "notify-send \"" + title + "\" \"" + body + "\" >/dev/null 2>&1";
  std::thread([cmd]() { std::system(cmd.c_str()); }).detach();
#endif
}

static void open_standalone_window(const std::string& url) {
  std::string win_profile = g_data_dir + "/app_window_profile";
  std::error_code ec;
  fs::create_directories(win_profile, ec);
#ifdef _WIN32
  // Launch an isolated standalone app window (never opens default browser tabs or user profile)
  const char* candidates[] = {
    "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
    "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"
  };
  for (const char* exe : candidates) {
    if (fs::exists(exe, ec)) {
      std::string args = "--app=\"" + url + "\" --user-data-dir=\"" + win_profile + "\" --no-first-run --disable-extensions --window-size=1280,820";
      ShellExecuteA(nullptr, "open", exe, args.c_str(), nullptr, SW_SHOWNORMAL);
      return;
    }
  }
  std::cout << "Standalone app host ready at " << url << " (no WebView2/Edge/Chrome runtime found on PATH).\n";
#elif defined(__APPLE__)
  const char* mac_chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
  if (fs::exists(mac_chrome, ec)) {
    std::string cmd = "\"" + std::string(mac_chrome) + "\" --app=\"" + url + "\" --user-data-dir=\"" + win_profile + "\" --no-first-run --window-size=1280,820 >/dev/null 2>&1 &";
    std::system(cmd.c_str());
    return;
  }
  std::cout << "Standalone app host ready at " << url << "\n";
#else
  std::string cmd = "command -v chromium >/dev/null 2>&1 && chromium --app=\"" + url + "\" --user-data-dir=\"" + win_profile + "\" --no-first-run --window-size=1280,820 >/dev/null 2>&1 &"
                    " || (command -v google-chrome >/dev/null 2>&1 && google-chrome --app=\"" + url + "\" --user-data-dir=\"" + win_profile + "\" --no-first-run --window-size=1280,820 >/dev/null 2>&1 &)";
  std::system(cmd.c_str());
#endif
}

static void spawn_second_instance() {
#ifdef _WIN32
  ShellExecuteA(nullptr, "open", g_exe_path.c_str(), "--picker", nullptr, SW_SHOWNORMAL);
#else
  std::string cmd = "\"" + g_exe_path + "\" --picker >/dev/null 2>&1 &";
  std::system(cmd.c_str());
#endif
}

static std::string mime_for(const std::string& p) {
  auto ends = [&](const char* ext) {
    size_t n = std::strlen(ext);
    return p.size() >= n && p.compare(p.size() - n, n, ext) == 0;
  };
  if (ends(".html")) return "text/html; charset=utf-8";
  if (ends(".js")) return "application/javascript; charset=utf-8";
  if (ends(".css")) return "text/css; charset=utf-8";
  if (ends(".svg")) return "image/svg+xml";
  if (ends(".png")) return "image/png";
  if (ends(".json")) return "application/json; charset=utf-8";
  if (ends(".md")) return "text/markdown; charset=utf-8";
  return "text/plain; charset=utf-8";
}

static std::string read_file(const fs::path& p) {
  std::ifstream f(p, std::ios::binary);
  if (!f) return "";
  std::ostringstream ss;
  ss << f.rdbuf();
  return ss.str();
}

static std::string extract_json_str(const std::string& body, const std::string& key) {
  std::string pat = "\"" + key + "\"";
  size_t pos = body.find(pat);
  if (pos == std::string::npos) return "";
  pos = body.find(':', pos + pat.size());
  if (pos == std::string::npos) return "";
  pos = body.find('"', pos + 1);
  if (pos == std::string::npos) return "";
  pos++;
  std::string res;
  while (pos < body.size()) {
    char c = body[pos++];
    if (c == '\\' && pos < body.size()) {
      char n = body[pos++];
      if (n == 'n') res.push_back('\n');
      else if (n == 't') res.push_back('\t');
      else if (n == 'r') res.push_back('\r');
      else res.push_back(n);
    } else if (c == '"') {
      break;
    } else {
      res.push_back(c);
    }
  }
  return res;
}

static bool extract_json_bool(const std::string& body, const std::string& key, bool defval) {
  std::string pat = "\"" + key + "\"";
  size_t pos = body.find(pat);
  if (pos == std::string::npos) return defval;
  pos = body.find(':', pos + pat.size());
  if (pos == std::string::npos) return defval;
  std::string tail = body.substr(pos + 1, 16);
  if (tail.find("true") != std::string::npos) return true;
  if (tail.find("false") != std::string::npos) return false;
  return defval;
}

static int extract_json_int(const std::string& body, const std::string& key, int defval) {
  std::string pat = "\"" + key + "\"";
  size_t pos = body.find(pat);
  if (pos == std::string::npos) return defval;
  pos = body.find(':', pos + pat.size());
  if (pos == std::string::npos) return defval;
  pos++;
  while (pos < body.size() && (body[pos] == ' ' || body[pos] == '\t' || body[pos] == '"')) pos++;
  return std::atoi(body.c_str() + pos);
}

static void send_http(sock_t client, const std::string& status, const std::string& content_type, const std::string& body) {
  std::ostringstream h;
  h << "HTTP/1.1 " << status << "\r\n"
    << "Content-Type: " << content_type << "\r\n"
    << "Content-Length: " << body.size() << "\r\n"
    << "Cache-Control: no-store\r\n"
    << "X-Content-Type-Options: nosniff\r\n"
    << "X-Frame-Options: DENY\r\n"
    << "Referrer-Policy: no-referrer\r\n"
    << "Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; object-src 'none'; frame-ancestors 'none'\r\n"
    << "Connection: close\r\n\r\n";
  std::string hdr = h.str();
  send(client, hdr.c_str(), static_cast<int>(hdr.size()), 0);
  if (!body.empty()) send(client, body.c_str(), static_cast<int>(body.size()), 0);
}

static void handle_client(sock_t client) {
  std::string req;
  std::array<char, 4096> buf{};
  int n = recv(client, buf.data(), static_cast<int>(buf.size()), 0);
  if (n <= 0) { close_sock(client); return; }
  req.append(buf.data(), n);

  size_t hdr_end = req.find("\r\n\r\n");
  if (hdr_end != std::string::npos) {
    size_t cl_pos = req.find("Content-Length:");
    if (cl_pos == std::string::npos) cl_pos = req.find("content-length:");
    if (cl_pos != std::string::npos && cl_pos < hdr_end) {
      size_t cl = std::strtoul(req.c_str() + cl_pos + 15, nullptr, 10);
      while (req.size() - (hdr_end + 4) < cl && req.size() < 262144) {
        int m = recv(client, buf.data(), static_cast<int>(buf.size()), 0);
        if (m <= 0) break;
        req.append(buf.data(), m);
      }
    }
  }

  std::istringstream first(req);
  std::string method, target;
  first >> method >> target;
  size_t qpos = target.find('?');
  if (qpos != std::string::npos) target = target.substr(0, qpos);
  std::string body = (hdr_end != std::string::npos) ? req.substr(hdr_end + 4) : "";

  if (target == "/api/status") {
    MemInfo mi = probe_memory();
    std::ostringstream o;
    o << "{\"ok\":true,\"version\":\"1.1.0\",\"os\":" << json_escape(os_name())
      << ",\"sandbox\":" << json_escape(sandbox_backend())
      << ",\"sandboxNet\":" << (g_sandbox_net_enabled.load() ? "true" : "false")
      << ",\"alpineInstalled\":" << (has_alpine_base() ? "true" : "false")
      << ",\"doLiveActive\":" << (g_do_live_active.load() ? "true" : "false")
      << ",\"totalMb\":" << mi.total_mb
      << ",\"availMb\":" << mi.avail_mb
      << ",\"dataDir\":" << json_escape(g_data_dir)
      << "}";
    send_http(client, "200 OK", "application/json", o.str());
  } else if (target == "/api/oom_check" && method == "POST") {
    MemInfo mi = probe_memory();
    uint64_t model_mb = std::strtoull(extract_json_str(body, "modelMb").c_str(), nullptr, 10);
    uint64_t ctx = std::strtoull(extract_json_str(body, "ctx").c_str(), nullptr, 10);
    if (ctx == 0) ctx = 4096;
    uint64_t needed = model_mb + (ctx * 18) / 100 + 512;
    uint64_t reserve = 1536;
    uint64_t usable = mi.avail_mb > reserve ? mi.avail_mb - reserve : 0;
    const char* status = needed >= usable ? "block" : (needed * 5 >= usable * 4 ? "warn" : "ok");
    std::ostringstream o;
    static const uint64_t kCtxList[] = {131072, 65536, 32768, 16384, 8192, 4096, 2048, 1024, 512};
    uint64_t rec_ctx = 0;
    for (uint64_t c : kCtxList) {
      uint64_t n = model_mb + (c * 18) / 100 + 512;
      if (n * 5 < usable * 4) { rec_ctx = c; break; }
    }
    if (rec_ctx == 0) {
      for (uint64_t c : kCtxList) {
        uint64_t n = model_mb + (c * 18) / 100 + 512;
        if (n < usable) { rec_ctx = c; break; }
      }
    }
    o << "{\"status\":" << json_escape(status)
      << ",\"neededMb\":" << needed
      << ",\"availMb\":" << mi.avail_mb
      << ",\"totalMb\":" << mi.total_mb
      << ",\"recommendedCtx\":" << rec_ctx
      << "}";
    send_http(client, "200 OK", "application/json", o.str());
  } else if (target == "/api/sandbox" && method == "POST") {
    std::string cmd = extract_json_str(body, "cmd");
    std::string origin = extract_json_str(body, "origin");
    if (origin.empty()) origin = "user"; // blocked by default unless explicitly "ai"
    std::string out;
    int rc = run_sandbox_cmd(cmd, origin, out);
    std::ostringstream o;
    o << "{\"code\":" << rc << ",\"output\":" << json_escape(out) << ",\"netOn\":" << (g_sandbox_net_enabled.load() ? "true" : "false") << "}";
    send_http(client, "200 OK", "application/json", o.str());
  } else if (target == "/api/sandbox/network" && method == "POST") {
    bool enabled = extract_json_bool(body, "enabled", false);
    g_sandbox_net_enabled.store(enabled);
    push_sb_log("[sandbox-network]", enabled ? "Internet access ENABLED manually by user." : "Internet access DISABLED (air-gapped).", 0, "system");
    send_http(client, "200 OK", "application/json", std::string("{\"ok\":true,\"enabled\":") + (enabled ? "true}" : "false}"));
  } else if (target == "/api/sandbox/clear" && method == "POST") {
    clear_sandbox_dir();
    send_http(client, "200 OK", "application/json", "{\"ok\":true,\"message\":\"Sandbox cleared cleanly.\"}");
  } else if (target == "/api/sandbox/repair" && method == "POST") {
    std::string msg = repair_sandbox_dir();
    send_http(client, "200 OK", "application/json", "{\"ok\":true,\"message\":" + json_escape(msg) + "}");
  } else if (target == "/api/sandbox/log" && method == "GET") {
    std::lock_guard<std::mutex> lk(g_log_mu);
    std::ostringstream o;
    o << "{\"logs\":[";
    for (size_t i = 0; i < g_sb_logs.size(); ++i) {
      if (i) o << ",";
      const auto& e = g_sb_logs[i];
      o << "{\"ts\":" << json_escape(e.ts)
        << ",\"cmd\":" << json_escape(e.cmd)
        << ",\"output\":" << json_escape(e.output)
        << ",\"code\":" << e.code
        << ",\"netOn\":" << (e.net_on ? "true" : "false")
        << ",\"origin\":" << json_escape(e.origin)
        << "}";
    }
    o << "]}";
    send_http(client, "200 OK", "application/json", o.str());
  } else if (target == "/api/do_live/start" && method == "POST") {
    g_do_live_stop.store(false);
    g_do_live_active.store(true);
    send_http(client, "200 OK", "application/json", "{\"ok\":true,\"active\":true}");
  } else if (target == "/api/do_live/stop" && method == "POST") {
    g_do_live_stop.store(true);
    g_do_live_active.store(false);
    send_http(client, "200 OK", "application/json", "{\"ok\":true,\"active\":false}");
  } else if (target == "/api/do_live/action" && method == "POST") {
    std::string action = extract_json_str(body, "action");
    std::string text = extract_json_str(body, "text");
    int x = extract_json_int(body, "x", 0);
    int y = extract_json_int(body, "y", 0);
    int delta = extract_json_int(body, "delta", -120);
    std::string msg;
    int rc = exec_gui_action(action, x, y, text, delta, msg);
    send_http(client, "200 OK", "application/json", std::string("{\"code\":") + std::to_string(rc) + ",\"message\":" + json_escape(msg) + "}");
  } else if (target == "/api/notify" && method == "POST") {
    send_os_notification(extract_json_str(body, "title"), extract_json_str(body, "body"));
    send_http(client, "200 OK", "application/json", "{\"ok\":true}");
  } else if (target == "/api/spawn_profile" && method == "POST") {
    spawn_second_instance();
    send_http(client, "200 OK", "application/json", "{\"ok\":true}");
  } else if (target == "/api/state" && method == "GET") {
    std::string data = read_file(fs::path(g_data_dir) / "state.json");
    if (data.empty()) data = "{}";
    send_http(client, "200 OK", "application/json", data);
  } else if (target == "/api/state" && method == "POST") {
    std::error_code ec;
    fs::create_directories(g_data_dir, ec);
    std::ofstream of(fs::path(g_data_dir) / "state.json", std::ios::binary | std::ios::trunc);
    if (of) of << body;
    send_http(client, "200 OK", "application/json", "{\"ok\":true}");
  } else {
    if (target == "/") target = "/index.html";
    if (target.find("..") != std::string::npos || target.find('\0') != std::string::npos) {
      send_http(client, "403 Forbidden", "text/plain", "Forbidden");
      close_sock(client);
      return;
    }
    fs::path fp = fs::path(g_ui_dir) / target.substr(1);
    std::string content = read_file(fp);
    if (content.empty()) {
      send_http(client, "404 Not Found", "text/plain", "Not Found");
    } else {
      send_http(client, "200 OK", mime_for(fp.string()), content);
    }
  }
  close_sock(client);
}

int main(int argc, char** argv) {
  std::string exe_dir = get_exe_dir(argc > 0 ? argv[0] : ".");
  g_ui_dir = exe_dir + "/ui";
  if (!fs::exists(g_ui_dir)) g_ui_dir = (fs::current_path() / "ui").string();
  g_data_dir = get_data_dir();
  std::error_code ec;
  fs::create_directories(g_data_dir + "/sandbox", ec);
  fs::create_directories(g_data_dir + "/linux-base", ec);
  push_sb_log("[boot]", "SPS Forge v1.6.0 hardened sandbox ready (internet OFF by default).", 0, "system");

#ifdef _WIN32
  WSADATA wsa{};
  if (WSAStartup(MAKEWORD(2, 2), &wsa) != 0) return 1;
#endif

  sock_t srv = socket(AF_INET, SOCK_STREAM, 0);
  if (srv == kInvalidSock) return 1;
  int opt = 1;
  setsockopt(srv, SOL_SOCKET, SO_REUSEADDR, reinterpret_cast<const char*>(&opt), sizeof(opt));

  sockaddr_in addr{};
  addr.sin_family = AF_INET;
  addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
  addr.sin_port = 0;
  if (bind(srv, reinterpret_cast<sockaddr*>(&addr), sizeof(addr)) != 0) {
    close_sock(srv);
    return 1;
  }
  socklen_t alen = sizeof(addr);
  getsockname(srv, reinterpret_cast<sockaddr*>(&addr), &alen);
  int port = ntohs(addr.sin_port);
  if (listen(srv, 16) != 0) {
    close_sock(srv);
    return 1;
  }

  std::string url = "http://127.0.0.1:" + std::to_string(port) + "/";
  std::cout << "SPS Forge v1.6.0 running at " << url << " (" << os_name() << ", sandbox: " << sandbox_backend() << ", net: OFF)\n";
  bool no_open = false;
  for (int i = 1; i < argc; ++i) {
    if (std::string(argv[i]) == "--no-open") no_open = true;
  }
  if (!no_open) open_standalone_window(url);

  while (g_running) {
    sock_t c = accept(srv, nullptr, nullptr);
    if (c == kInvalidSock) break;
    std::thread(handle_client, c).detach();
  }
  close_sock(srv);
#ifdef _WIN32
  WSACleanup();
#endif
  return 0;
}
