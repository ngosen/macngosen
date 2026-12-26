// Terminals that take no script to run from `open`: each is started with a
// home folder of this run's own, whose settings make the script its shell.
// The settings and sessions of the user are neither read nor written.

import AppKit

let homedTerminals = [
    "co.zeit.hyper", "org.tabby", "com.cmuxterm.app", "com.mitchellh.ghostty", "net.kovidgoyal.kitty", "org.alacritty",
    "com.github.wez.wezterm", "com.raphaelamorim.rio",
]

func openWithOwnHome(_ bundle: String, folder: URL, script: String) throws {
    let home = folder.appendingPathComponent("home")
    // Rio ends at once in a home that does not exist.
    try FileManager.default.createDirectory(at: home, withIntermediateDirectories: true)
    func write(_ text: String, _ path: String) throws {
        let file = home.appendingPathComponent(path)
        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try text.write(to: file, atomically: true, encoding: .utf8)
    }
    var arguments = ["-n", "-b", bundle, "--env", "HOME=\(home.path)", "--env", "CFFIXED_USER_HOME=\(home.path)"]
    switch bundle {
    case "co.zeit.hyper":
        try write(
            "module.exports = { config: { shell: \"\(script)\", shellArgs: [], disableAutoUpdates: true }, plugins: [], localPlugins: [], keymaps: {} };\n",
            ".hyper.js")
        arguments += ["--args", "--user-data-dir=\(home.path)/data"]
    case "org.tabby":
        try write(
            """
            version: 7
            enableAnalytics: false
            enableAutomaticUpdates: false
            enableWelcomeTab: false
            profiles:
              - name: measure
                type: local
                id: "local:custom:measure:1"
                options:
                  command: \(script)
            terminal:
              profile: "local:custom:measure:1"
              autoOpen: true

            """, "tabby/config.yaml")
        arguments += ["--env", "TABBY_CONFIG_DIRECTORY=\(home.path)/tabby", "--args", "--user-data-dir=\(home.path)/data"]
    case "net.kovidgoyal.kitty":
        try write("update_check_interval 0\nconfirm_os_window_close 0\n", ".config/kitty/kitty.conf")
        arguments += ["--args", script]
    case "org.alacritty", "com.raphaelamorim.rio":
        arguments += ["--args", "-e", script]
    case "com.github.wez.wezterm":
        try write("return { check_for_updates = false }\n", ".wezterm.lua")
        arguments += ["--args", "start", "--", script]
    default:
        try write("command = \(script)\n", ".config/ghostty/config")
    }
    try run("/usr/bin/open", arguments)
}

/// Some ask before they quit. What this run started has nothing to keep.
func quitHomed(_ bundle: String) {
    for app in NSRunningApplication.runningApplications(withBundleIdentifier: bundle) { app.forceTerminate() }
    usleep(500_000)
}
