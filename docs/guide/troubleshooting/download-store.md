<!-- doc_type: troubleshooting -->

# Fix a download that cannot be stored

Use this page when `bootstrap` verified a download but cannot keep it.
The messages come from `bootstrap::Error`, which needs the `bootstrap` feature.
Each entry starts with the message as the crate prints it.

## Error: the bootstrap cache at {#cache}

<!-- error: bootstrap::Error::Cache -->

The message reads:

```text
the bootstrap cache at `<path>` cannot be used: <reason>; fix it, or name
another directory with `with_cache_dir`
```

When no cache directory can be found, the message is the reason alone:

```text
no cache directory is known for this user; set one with `with_cache_dir`
```

It comes from `bootstrap::Error::Cache`.
For the reason "kept changing", the right action is to retry the call.
The closing advice about another directory only helps if retries keep failing.

This issue occurs when a check on the cache root or on a directory below it
fails, or when an install step cannot finish.
The `<reason>` names the check.

The cache root is the directory that holds `ocx-sdk`.
On Unix a root is refused when another user could rename entries in it.
These are the three reasons.
Each one ends with ``; choose a private directory with `with_cache_dir` ``:

```text
the cache root is writable by everyone and has no sticky bit, so another
user could replace the cache inside it

the cache root belongs to another user, who could replace the cache inside
it

the cache root belongs to root and is writable by its group, so another
user could replace the cache inside it
```

- Writable by everyone: run `chmod o-w` on the root, or set the sticky bit.
- Another user owns it: a user other than you and root owns the root.
- Root owns it and its group can write: run `chmod g-w` on the root.

For any of the three, pick a private directory with `with_cache_dir`.
On Linux you can also set `XDG_CACHE_HOME` to a private directory, because the
default root comes from it.
See [the options](../bootstrap.md#options).

The `ocx-sdk` directory and the ones below it must be real directories.
The symbolic-link and not-a-directory refusals apply on every system.
On Unix they must also belong to you, and no one else may write to them.
These are the reasons for a refusal:

```text
the cache directory is a symbolic link; use a real directory

the cache path is not a directory

the cache directory is writable by its group or by everyone; run `chmod
go-w` on it

the cache directory belongs to another user; remove it or choose another
cache directory

the cache directory is not writable by you; it belongs to another user or
has no owner write bit
```

- A symbolic link: replace the link with a directory.
- Not a directory: remove the file at that path.
- Writable by its group or by everyone: run `chmod go-w` on the directory.
- Another user owns it: remove the directory, or choose another one with
  `with_cache_dir`.
- Not writable by you: give yourself write access, or choose another directory
  with `with_cache_dir`.

These reasons mean the root cannot be found or resolved, or that the root or
the entry did not stay stable:

```text
no cache directory is known for this user; set one with `with_cache_dir`

the cache root cannot be resolved (<error>); a symbolic link there must
point at a directory

the cache root is not a directory

the cache directory was replaced after it was checked; retry

the cache directory was replaced while it was checked; retry

the cache entry kept changing while it was checked (last handshake:
<error>); retry the call. If it keeps happening, another process is
rewriting the entry

the version `<version>` is not a version name: use only 0-9, A-Z, a-z, `.`,
`+` and `-`
```

- No cache directory is known: no home directory is set.
  Call `with_cache_dir`, or set `XDG_CACHE_HOME` on Linux.
- Cannot be resolved: make the link point at a directory.
- The root is not a directory: remove the file at that path.
- Replaced: another process swapped the directory.
  Retry the call, and find out which process writes there.
- Kept changing: another process replaced the entry while the call checked it.
  The `<error>` is the last handshake failure.
  Retry the call.
  If it keeps happening, find the process that rewrites the cache entry.
- Not a version name: pass `with_version` a version that uses only those
  characters.

These reasons come from the install step and carry the OS error:

```text
cannot move the unusable install aside: <error>

cannot move the new install into place: <error>

cannot replace the install in place: failed to <step>: <error>
```

The `<step>` is one of these:

```text
remove the source record

move the old binary aside

move the new binary into place

write the source record
```

The first two reasons apply on every system.
The third happens only on the fallback path, when the entry directory cannot
be renamed.
That is the case on Windows while a process runs the installed binary.

Check the permissions of the entry, and that no process holds it.
The next call drops a half-replaced entry.

## Error: cannot access {#io}

<!-- error: bootstrap::Error::Io -->

The message reads:

```text
cannot access `<path>`: <io error>; check that the path exists and that you may
write there
```

It comes from `bootstrap::Error::Io`.

This issue occurs when a file operation on `<path>` fails, for example because
a parent directory is missing or another user owns it.

Check that the path exists and that you may write there.
