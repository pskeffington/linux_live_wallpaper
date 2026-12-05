#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
source_file="$repo_root/src/main.rs"

close_handler="$(sed -n '/controls_window.connect_close_request/,/});/p' "$source_file")"
grep -Fq 'controller.set_visible(false);' <<<"$close_handler"
grep -Fq 'gtk::glib::Propagation::Stop' <<<"$close_handler"
if grep -Eq 'app\.quit\(\)|application\.quit\(\)' <<<"$close_handler"; then
  printf '%s\n' 'Closing the controller must not quit the wallpaper.' >&2
  exit 1
fi

quit_button_handler="$(sed -n '/quit_button.connect_clicked/,/^[[:space:]]*}/p' "$source_file")"
grep -Fq 'app.quit()' <<<"$quit_button_handler"
grep -Fq 'Quit wallpaper' "$source_file"
grep -Fq 'Close this window to hide the controller' "$source_file"
grep -Fq '"com.canonical.dbusmenu"' "$source_file"
grep -Fq "'/MenuBar'" "$source_file"
grep -Fq '"Open Controller"' "$source_file"
grep -Fq '"Quit Wallpaper"' "$source_file"
grep -Fq '2 => menu_application.quit()' "$source_file"

printf '%s\n' 'Controller close hides the window; tray menu has Open Controller and Quit Wallpaper actions.'
