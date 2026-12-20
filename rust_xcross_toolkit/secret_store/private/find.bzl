"""Convention file lookup shared by the secret store adapters."""

def find(files, path):
    """Returns the file whose path ends with `path`, or None."""
    for file in files:
        if file.path == path or file.path.endswith("/" + path):
            return file
    return None
