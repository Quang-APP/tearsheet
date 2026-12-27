#!/bin/sh
# Gộp bản mới (nếu có file cập nhật) rồi đẩy mã nguồn lên GitHub. Chạy lại lúc nào cũng được.
# up.sh [file cập nhật] [--yes] [--no-github]
#   file cập nhật  tearsheet-….bundle; không ghi thì tự tìm trong thư mục này và thư mục Tải xuống
#   --yes          đồng ý mọi bước, không hỏi
#   --no-github    chỉ gộp bản mới, không đẩy lên GitHub
# Không bao giờ hỏi mật khẩu hay token: gh tự đăng nhập trong trình duyệt.
# Ngoặc nhọn để sh đọc hết file trước khi chạy, vì file này có thể được thay giữa chừng.
{
start=$PWD
cd "$(dirname "$0")" || exit 1
yes= github=1 file= again=
for a in "$@"; do
    case $a in
        --yes|-y) yes=1;; --no-github) github=;; --again) again=1;;
        --help|-h) sed -n '2,7s/^# //p' "$0"; exit 0;;
        -*) echo "Không hiểu $a. Xem: ./up.sh --help"; exit 1;;
        *) case $a in /*|?:*) file=$a;; *) file=$start/$a;; esac;;
    esac
done
say() { printf '%s\n' "$*"; }
good() { printf '✓ %s\n' "$*"; }
stop() { printf '\nDừng lại: %s\n' "$*" >&2; exit 1; }
# ask "Câu hỏi" : Enter là có
ask() {
    [ -n "$yes" ] && { say "$1 có"; return 0; }
    while :; do
        printf '%s [C/k] ' "$1"; read -r r || { say; stop "chưa làm gì thêm."; }
        case $r in ""|c|C|co|có|y|Y|yes) return 0;; k|K|ko|không|khong|n|N|no) return 1;; esac
    done
}
command -v git >/dev/null 2>&1 || stop "máy chưa có git. Cài ở https://git-scm.com/downloads rồi chạy lại."
[ -d .git ] || stop "thư mục này không còn lịch sử git. Tải bản .zip đầy đủ rồi giải nén vào thư mục mới."
version() { sed -n 's/^version = "\(.*\)"/\1/p' | head -1; }
now=$(version < Cargo.toml)
# above A B : A mới hơn B
above() { [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -t. -k1,1n -k2,2n -k3,3n | tail -1)" = "$1" ]; }

# Windows không có dấu "chạy được" trên file; đừng để git ghi nhầm là đã mất.
case $(uname -s) in MINGW*|MSYS*|CYGWIN*) git config core.filemode false;; esac

name() {
    [ -n "$(git config user.email)" ] && return
    # Lấy địa chỉ riêng tư của GitHub, chỉ cho thư mục này.
    me=$(gh api user --jq '"\(.id)+\(.login)@users.noreply.github.com \(.login)"' 2>/dev/null) || me=
    git config user.email "${me%% *}"; git config user.name "${me##* }"
    [ -n "$me" ] || { git config user.email tearsheet@example.invalid; git config user.name Tearsheet; }
}
save() {
    name
    git add -A || stop "git add không chạy được."
    git diff --cached --quiet || git commit -q -m "Sửa trên máy mình" || stop "git commit không chạy được."
}

# ---- bản mới, trong một file
if [ -z "$again" ]; then
    if [ -z "$file" ]; then
        best=$now down=$(xdg-user-dir DOWNLOAD 2>/dev/null)
        for d in "." "$HOME/Downloads" "$down"; do
            [ -n "$d" ] || continue
            for f in "$d"/tearsheet-*.bundle; do
                [ -f "$f" ] || continue
                # Trình duyệt thêm " (1)" khi tải lần hai.
                v=$(basename "$f" | sed -n 's/^tearsheet-\([0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*\)\( *([0-9]*)\)*\.bundle$/\1/p')
                [ -n "$v" ] && above "$v" "$best" && best=$v && file=$f
            done
        done
    elif [ ! -f "$file" ]; then stop "không thấy file $file"; fi
    if [ -n "$file" ]; then
        git bundle verify -q "$file" >/dev/null 2>&1 || stop "$file không dùng được cho thư mục này. Tải lại file, hoặc tải bản .zip đầy đủ."
        git fetch -q "$file" "+refs/heads/main:refs/tearsheet/new" || stop "không đọc được file cập nhật."
        next=$(git show refs/tearsheet/new:Cargo.toml | version)
        if git merge-base --is-ancestor refs/tearsheet/new HEAD; then good "Thư mục này đã có bản $next"
        elif ask "Gộp bản $next vào mã nguồn ở đây (đang là $now)? Chỗ bạn đã sửa được giữ lại."; then
            save
            if git merge --no-edit -q -m "Tearsheet $next" refs/tearsheet/new >/dev/null 2>&1; then
                good "Đã gộp bản $next"
                # File này có thể cũng vừa đổi, nên bản mới của nó làm tiếp.
                set -- --again; [ -n "$yes" ] && set -- "$@" --yes; [ -n "$github" ] || set -- "$@" --no-github
                exec sh ./up.sh "$@"
            fi
            both=$(git diff --name-only --diff-filter=U | sed 's/^/  /')
            git merge --abort 2>/dev/null; git branch -f "ban-$next" refs/tearsheet/new
            stop "bạn và bản mới cùng sửa những file này nên cần một người chọn:
$both

Mã nguồn của bạn giữ nguyên, chưa đẩy gì. Bản mới nằm ở nhánh ban-$next:
  git merge ban-$next
Sửa các file trên, commit, rồi chạy lại. Mở Claude Code trong thư mục này và nhờ gộp nhánh ban-$next cũng được."
        else say "Chưa gộp."; fi
    fi
fi

# ---- GitHub
[ -n "$github" ] || exit 0
command -v gh >/dev/null 2>&1 || stop "máy chưa có gh. Cài ở https://cli.github.com rồi chạy lại."
if ! gh auth status --hostname github.com >/dev/null 2>&1; then
    say "Chưa đăng nhập GitHub. Lệnh của GitHub sẽ mở trình duyệt để bạn đăng nhập."
    gh auth login --hostname github.com --git-protocol https --web || stop "chưa đăng nhập được GitHub."
fi
who=$(gh api user --jq .login) || stop "GitHub không trả lời."
gh auth setup-git >/dev/null 2>&1
save
branch=$(git rev-parse --abbrev-ref HEAD)
push() {
    to=$(git remote get-url origin)
    git fetch -q origin 2>/dev/null
    if git rev-parse -q --verify "origin/$branch" >/dev/null && [ "$(git rev-parse HEAD)" = "$(git rev-parse "origin/$branch")" ]; then good "GitHub đã có đủ mọi thứ: $to"; exit 0; fi
    ask "Đẩy lên $to?" || { say "Chưa đẩy."; exit 0; }
    git push -q -u origin "$branch" || stop "GitHub chưa nhận. Nếu repo có thay đổi mà máy này chưa có, chạy: git pull --no-rebase origin $branch rồi chạy lại."
    good "Đã đẩy lên $to"
}
if git remote get-url origin >/dev/null 2>&1; then push; exit 0; fi
while :; do
    repo=
    [ -n "$yes" ] || { printf 'Tên repo trên GitHub của %s (Enter để dùng tearsheet): ' "$who"; read -r repo || stop "chưa làm gì thêm."; }
    repo=${repo:-tearsheet}
    case $repo in *[!A-Za-z0-9._-]*) say "Tên chỉ gồm chữ không dấu, số, gạch nối, chấm."; continue;; esac
    if gh api "repos/$who/$repo" >/dev/null 2>&1; then
        if ask "Bạn đã có repo $who/$repo. Cập nhật repo đó bằng bản này?"; then git remote add origin "https://github.com/$who/$repo.git"; push; exit 0; fi
        [ -n "$yes" ] && exit 1
        say "Vậy chọn tên khác nhé."
    else
        ask "Tạo repo RIÊNG TƯ $who/$repo và đẩy mã nguồn lên?" || { say "Chưa tạo repo."; exit 0; }
        gh repo create "$who/$repo" --private --source . --remote origin --push || stop "GitHub chưa nhận. Đọc dòng lỗi ở trên."
        good "Đã đẩy lên https://github.com/$who/$repo"; exit 0
    fi
done
exit 0
}
