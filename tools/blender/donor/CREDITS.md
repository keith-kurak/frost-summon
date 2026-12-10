# Donor body

`LowPolyGirl.blend` is "LowPoly Girl + Rigs" by TheHesing, from Blend Swap
(blend #90993, https://www.blendswap.com/blends/view/90993).

License: Creative Commons Attribution. The license file that came with the download
says CC BY 3.0; the Blend Swap page says CC BY 4.0.

Changes made here: `tools/blender/donor.py` moves the model's bones onto each
character's rig, renames its weights, removes the head, hands and feet (and, for Mira,
the legs), reshapes the chest and hips, and subdivides the result. The bodies of
`art/mira.glb` and `art/maiden.glb` come from it. The heads, hands, hair and clothes
do not.

# Donor head

`cgc_character_female_basemesh.blend` is "Female Body Character Basemesh" by cgcookie,
from Blend Swap (blend #26312, http://www.blendswap.com/blends/view/26312).

License: Creative Commons Attribution 3.0.

Changes made here: `tools/blender/face.py` cuts the head off at the jaw, closes the
cut, scales it to each character's head, reshapes the eyes, nose, lips, cheeks and
temples, adds an inner rim to the eye openings and subdivides the result. The heads of
`art/mira.glb` and `art/maiden.glb` come from it. The rest of that model is not used.
