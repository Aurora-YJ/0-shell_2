use std::fs;
use std::io;
use std::env;
use std::path::Path;

pub fn rm(args: &[&str]) -> io::Result<()> {
    let mut files = Vec::new();
    let mut recursive = false;

    for a in args {
        if a.starts_with('-') {
            for c in a.chars().skip(1) {
                match c {
                    'r' => recursive = true, 
                    _ => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            format!("rm: invalid option -- '{}'", c),
                        ));
                    }
                }
            }
        } else {
            files.push(a);
        }
    }

    for file in files {
        let path = Path::new(file);

        if !path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("rm: cannot remove '{}': No such file or directory", file),
            ));
        }

        if path.is_file() {
            fs::remove_file(path)?;
        }
        else if path.is_dir() {
            if recursive {
                // Canonicalize paths to correctly handle '..' and symlinks
                let current = env::current_dir()?.canonicalize()?;
                let target = path.canonicalize()?;

                // Prevent deleting cwd or parent directories of cwd
                if current.starts_with(&target) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        format!(
                            "rm: cannot remove '{}': directory is current working directory or parent",
                            target.display()
                        ),
                    ));
                }

                // Recursive deletion
                fs::remove_dir_all(&target)?;
            } else {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!("rm: cannot remove '{}': Is a directory", file),
                ));
            }
        }
    }

    Ok(())
}
