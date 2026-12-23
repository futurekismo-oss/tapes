{ pkgs, ... }: {
  languages.rust.enable = true;

  packages = with pkgs; [
    sccache
  ];

  scripts.bump-version.exec = ''
    exec ${pkgs.zsh}/bin/zsh -c '
      if [ -z "$1" ] || [ -z "$2" ]; then
        echo "Usage: bump-version <old-version> <new-version>"
        exit 1
      fi
      old="''${1//./\\.}"
      files=$(git grep -l "$1")
      if [ -z "$files" ]; then
        echo "Error: Version $1 not found in tracked files."
        exit 1
      fi
      print -r -- "$files" | xargs -r sed -i "s/$old/$2/g"
      echo "Successfully bumped version from $1 to $2 across the repo!"
    ' _ "$@"
  '';

  scripts.release-version.exec = ''
    exec ${pkgs.zsh}/bin/zsh -c '
      if [ -z "$1" ] || [ -z "$2" ]; then
        echo "Usage: release-version <old-version> <new-version>"
        exit 1
      fi

      if [ -n "$(git status --porcelain)" ]; then
        echo "Error: Working tree is dirty. Commit or stash changes before running release-version."
        exit 1
      fi

      git switch main

      bump-version "$1" "$2" || exit 1

      if [ -z "$(git status --porcelain)" ]; then
        echo "Error: No files were modified."
        exit 1
      fi

      git add -A
      git commit -m "chore(release): version bump $1 -> $2"
      git push

      label="Release"
      vared -p "Release label: " label < /dev/tty > /dev/tty
      if [ -z "$label" ]; then
        label="Release"
      fi

      today=$(date +%d-%m-%Y)
      git tag "v$2" -m "$label: v$2 [$today]"
      git push --tags

      echo "Released v$2 successfully!"
    ' _ "$@"
  '';
}
