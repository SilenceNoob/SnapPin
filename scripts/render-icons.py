"""Rebuild the optional 3D artwork with Blender 5.3.

Run from the project root:
    blender -b --factory-startup --python-exit-code 1 -P scripts/render-icons.py -- assets
Both PNGs are checked in. Neither Cargo nor the application needs Blender.
"""

import math
import sys
from pathlib import Path

import bpy
from mathutils import Euler, Vector

out = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.render.resolution_percentage = 100
scene.render.film_transparent = True
scene.render.image_settings.file_format = "PNG"
scene.render.image_settings.color_mode = "RGBA"
scene.render.image_settings.color_depth = "8"
scene.render.dither_intensity = 0
scene.view_settings.exposure = -1.28
scene.cycles.samples = 96
scene.cycles.max_bounces = 6
scene.cycles.use_denoising = True
scene.cycles.use_adaptive_sampling = False
scene.view_settings.view_transform = "Standard"
scene.world = bpy.data.worlds.new("Grey cyclorama")
scene.world.color = (0.060,) * 3
bpy.ops.object.camera_add(location=(0, 0, 9))
camera = scene.camera = bpy.context.object
camera.data.type = "ORTHO"
camera.data.ortho_scale = 3.9

# Enforce exact monochrome after ray tracing and denoising, with straight PNG alpha.
tree = bpy.data.node_groups.new("Monochrome", "CompositorNodeTree")
scene.compositing_node_group = tree
tree.interface.new_socket(name="Image", in_out="OUTPUT", socket_type="NodeSocketColor")
layers = tree.nodes.new("CompositorNodeRLayers")
luma = tree.nodes.new("CompositorNodeRGBToBW")
alpha = tree.nodes.new("CompositorNodeCombineColor")
output = tree.nodes.new("NodeGroupOutput")
tree.links.new(layers.outputs["Image"], luma.inputs[0])
for name in ("Red", "Green", "Blue"):
    tree.links.new(luma.outputs[0], alpha.inputs[name])
tree.links.new(layers.outputs["Alpha"], alpha.inputs["Alpha"])
tree.links.new(alpha.outputs[0], output.inputs[0])


def softbox(at, w, h, watts):
    bpy.ops.object.light_add(type="AREA", location=at)
    lamp = bpy.context.object
    lamp.data.shape = "RECTANGLE"
    lamp.data.size = w
    lamp.data.size_y = h
    lamp.data.energy = watts
    lamp.rotation_euler = (-lamp.location).to_track_quat("-Z", "Y").to_euler()


softbox((-3.6, 5, 4.4), 4.4, 6, 490)
softbox((4.4, 1.0, 2.1), 1.55, 6, 245)
softbox((0.1, -4, 1), 4.5, 0.8, 100)
softbox((1.0, 2, -4), 5.0, 4.0, 370)
softbox((3.5, 3.6, -1.9), 1.6, 4, 105)
softbox((2.2, -2.65, 5.2), 2.8, 4.0, 155)
softbox((-5, -2, -0.5), 1, 5, 180)
softbox((-0.7, 0.4, 6), 5.5, 1.45, 90)


def finish(name, luminance, metal, rough):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (luminance,) * 3 + (1.0,)
    shader.inputs["Metallic"].default_value = metal
    shader.inputs["Roughness"].default_value = rough
    return mat


alloy = finish("Satin aluminium", 0.70, 0.68, 0.315)
bright = finish("Pearl", 0.62, 0.54, 0.34)
shiny = finish("Polished steel", 0.84, 0.92, 0.18)
ink = finish("Graphite", 0.075, 0.52, 0.31)
items = []


def mesh(name, vs, fs, material):
    data = bpy.data.meshes.new(name)
    data.from_pydata(vs, [], fs)
    data.update()
    obj = bpy.data.objects.new(name, data)
    scene.collection.objects.link(obj)
    obj.data.materials.append(material)
    items.append(obj)
    return obj


def revolve(name, profile, material):
    axis = Vector((0.58, 0.69, 0.52)).normalized()
    q = Vector((0, 0, 1)).rotation_difference(axis)
    vertices = []
    faces = []
    n = 96
    for r, z in profile:
        for i in range(n):
            t = i * 2 * math.pi / n
            vertices.append(
                q @ Vector((r * math.cos(t), r * math.sin(t), z))
                + Vector((-0.09, -0.09, 0.0))
            )
    for j in range(len(profile) - 1):
        for i in range(n):
            a, b = j * n + i, j * n + (i + 1) % n
            faces.append((a, b, b + n, a + n))
    faces.extend(
        (tuple(reversed(range(n))), tuple(range(len(vertices) - n, len(vertices))))
    )
    obj = mesh(name, vertices, faces, material)
    for f in obj.data.polygons[:-2]:
        f.use_smooth = True


def plate(name, outline, depth, bevel, material, rot, pos):
    n = len(outline)
    if (
        sum(
            x * y1 - y * x1
            for ((x, y), (x1, y1)) in zip(outline, outline[1:] + outline[:1])
        )
        < 0
    ):
        outline = list(reversed(outline))
    vs = [(x, y, z) for z in (-depth / 2, depth / 2) for x, y in outline]
    fs = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
    for i in range(n):
        j = (i + 1) % n
        fs.append((i, j, j + n, i + n))
    obj = mesh(name, vs, fs, material)
    obj.location = pos
    obj.rotation_euler = rot
    mod = obj.modifiers.new("Soft corners", "BEVEL")
    mod.width = bevel
    mod.segments = 9
    mod.harden_normals = True
    mod = obj.modifiers.new("Face normals", "WEIGHTED_NORMAL")
    mod.keep_sharp = True


def render(name):
    scene.render.resolution_x = scene.render.resolution_y = (
        104 if name == "pin" else 96
    ) * 4
    scene.render.filepath = str(out / (name + ".png"))
    bpy.ops.render.render(write_still=True)
    for obj in items:
        bpy.data.objects.remove(obj, do_unlink=True)
    items.clear()


revolve("Point", [(0.006, -2.12), (0.094, -1.65), (0.097, -1.5), (0.097, -0.59)], shiny)
revolve(
    "Collar",
    [
        (0.13, -0.71),
        (0.72, -0.71),
        (0.86, -0.70),
        (0.92, -0.68),
        (0.951, -0.646),
        (0.96, -0.605),
        (0.948, -0.55),
        (0.89, -0.47),
        (0.80, -0.385),
        (0.68, -0.292),
        (0.54, -0.20),
        (0.47, -0.165),
        (0.434, -0.12),
        (0.422, -0.06),
        (0.426, 0.04),
        (0.49, 0.52),
        (0.56, 0.78),
        (0.59, 0.86),
        (0.65, 0.90),
    ],
    alloy,
)
revolve("Detail", [(0.635, 0.852), (0.676, 0.86), (0.698, 0.92)], ink)
revolve(
    "Cap",
    [
        (0.46, 0.89),
        (0.73, 0.89),
        (0.77, 0.90),
        (0.81, 0.925),
        (0.827, 0.957),
        (0.83, 1.096),
        (0.826, 1.127),
        (0.812, 1.155),
        (0.784, 1.18),
        (0.748, 1.19),
        (0.675, 1.2),
        (0.115, 1.202),
    ],
    bright,
)
render("pin")

# Open viewfinder corners and a foreground selection arrow.
rot = Euler((-0.16, -0.29, 0.08))
for sx, sy in [(1, 1), (-1, 1), (-1, -1)]:
    outline = [
        (sx * x, sy * y)
        for x, y in [
            (0.43, 1.24),
            (1.1, 1.24),
            (1.27, 1.21),
            (1.4, 1.12),
            (1.49, 0.98),
            (1.52, 0.81),
            (1.52, 0.27),
            (1.23, 0.27),
            (1.23, 0.80),
            (1.22, 0.86),
            (1.18, 0.92),
            (1.1, 0.95),
            (0.43, 0.95),
        ]
    ]
    plate("Bracket", outline, 0.24, 0.064, alloy, rot, (-0.115, 0.18, 0))
arrow = [
    (0, 0),
    (0.44, -1.53),
    (0.72, -1.02),
    (1.161, -1.562),
    (1.445, -1.332),
    (1.014, -0.802),
    (1.57, -0.658),
]
plate(
    "Pointer",
    arrow,
    0.245,
    0.052,
    bright,
    Euler((0.17, 0.21, -0.04)),
    (-0.12, 0.28, 1.16),
)
render("scan")
