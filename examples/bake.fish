#!/usr/bin/fish
set -l glb mangrove_hex_tile.glb
set -l iso $XDG_RUNTIME_DIR/iso
mkdir -p $iso

npx @morphosource/gltf-scale $glb /tmp/tile.glb (math 1/6)

set -l glb /tmp/tile.glb

set -g ISO_ANGLE (math "asin(1 / sqrt(3)) * 180 / pi")
set -l sun 180,(math 90-13) # south, 13° latitude

set -l base $iso/sun
rm $base.png
glbviewer $glb --ortho --view $sun --output $base.png --light $sun
viu $base.png
magick $base.png -alpha extract -threshold 50% -depth 16 \
  \( +clone -morphology Distance Euclidean:4,16! \) \
  \( +clone -negate -morphology Distance Euclidean:4,16! \) \
  -delete 0 -compose Mathematics -define compose:args="0,0.5,-0.5,0.5" -composite \
  -colorspace Gray -depth 16 {$base}_sdf_16bit.png
viu {$base}_sdf_16bit.png

for yaw in (seq 0 60 360)
	set -l base $iso/$yaw
	#rm $base.png
    glbviewer $glb --light $sun --ortho --view $yaw,$ISO_ANGLE --output $base.png
    viu $base.png
	glbviewer $glb --light $sun --ortho --view $yaw,$ISO_ANGLE --output {$base}_n.png --normals
    viu {$base}_n.png
	glbviewer $glb --light $sun --ortho --view $yaw,$ISO_ANGLE --output {$base}_y.png --world-y
    viu {$base}_y.png
end
