# Locates the newest espup-installed ESP toolchains under the rustup home.
# Override the root with ESP_TOOLCHAIN_ROOT if the toolchains live elsewhere.
_esp_root="${ESP_TOOLCHAIN_ROOT:-${RUSTUP_HOME:-$HOME/.rustup}/toolchains/${RUSTUP_TOOLCHAIN:-esp}}"

_esp_latest() {
	for _esp_dir in $1; do
		[ -e "$_esp_dir" ] && printf '%s\n' "$_esp_dir"
	done | sort -V | tail -n 1
}

_esp_clang_lib="$(_esp_latest "$_esp_root/xtensa-esp32-elf-clang/*/esp-clang/lib")"
_esp_gcc_bin="$(_esp_latest "$_esp_root/xtensa-esp-elf/*/xtensa-esp-elf/bin")"

[ -n "$_esp_clang_lib" ] && export LIBCLANG_PATH="$_esp_clang_lib"
[ -n "$_esp_gcc_bin" ] && export PATH="$_esp_gcc_bin:$PATH"

unset _esp_root _esp_dir _esp_clang_lib _esp_gcc_bin
unset -f _esp_latest
