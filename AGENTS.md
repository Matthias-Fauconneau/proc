# Repository Rules for AI Agents

- **Never delete files** in this repository (`rm`, `git rm`, or removing existing examples, assets, docs, or source files). Always preserve existing files unless explicitly instructed to delete a specific file.
- When adding a new `.ulam` example, create a new file in `examples/`, compile it to `.glb` (`cargo run --release -- examples/<name>.ulam`), and save its best render alongside it (`glbviewer --output examples/<name>.png --size 1280x960 --view <VIEW> examples/<name>.glb`), leaving all existing examples untouched.
- **Never complicate a `.ulam` script to pose it** (e.g., adding tilt/rotation transforms just for framing). Keep models in clean canonical object-space coordinates and pose using `glbviewer --view <YAW,PITCH[,ROLL]>` instead.
