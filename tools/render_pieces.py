"""Build the embedded piece atlases with Blender and Pillow."""

from math import cos, pi, sin
from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess
import sys

PIECES = ("pawn", "knight", "bishop", "rook", "queen", "king")
SIDES = ("white", "black")
THEMES = ("military", "classic", "robots")
TILE = 160
ROOT = Path(__file__).resolve().parents[1]


def build_atlases(themes):
    from PIL import Image, ImageDraw, ImageFilter

    with TemporaryDirectory() as directory:
        subprocess.run(
            ["blender", "-b", "-t", "3", "--python-exit-code", "1",
             "--python", __file__, "--", directory, *themes],
            check=True,
        )
        for theme in themes:
            atlas = Image.new("RGBA", (TILE * len(PIECES), TILE * len(SIDES)))
            for row, side in enumerate(SIDES):
                for column, piece in enumerate(PIECES):
                    path = Path(directory) / f"{theme}-{side}-{piece}.png"
                    with Image.open(path) as rendered:
                        rgba = rendered.convert("RGBA")
                    sprite = rgba.crop(rgba.getchannel("A").getbbox())
                    if theme == "classic":
                        # Use the king's height to keep a consistent baseline and scale.
                        with Image.open(Path(directory) / f"classic-{side}-king.png") as king:
                            _, top, _, bottom = king.getchannel("A").getbbox()
                        scale = 136 / (bottom - top)
                        if piece == "pawn":
                            scale *= 1.12
                        width_scale = scale * 1.16
                        x_center, baseline = TILE // 2, 149
                    elif theme == "robots":
                        height = (114, 130, 134, 131, 139, 143)[column]
                        scale = min(144 / sprite.width, height / sprite.height)
                        width_scale = scale
                        x_center, baseline = TILE // 2 + 3, 151
                    else:
                        scale = min(142 / sprite.width, 115 / sprite.height)
                        width_scale = scale
                        x_center, baseline = TILE // 2 + 2, 80 + round(sprite.height * scale / 2)
                    sprite = sprite.resize(
                        (round(sprite.width * width_scale), round(sprite.height * scale)),
                        Image.Resampling.LANCZOS,
                    )
                    tile = Image.new("RGBA", (TILE, TILE))
                    ground = Image.new("L", tile.size)
                    if theme in ("classic", "robots"):
                        shadow_width = sprite.width * 0.48
                        shadow_y = baseline - 11
                    else:
                        shadow_width = sprite.width * 0.34
                        shadow_y = baseline - sprite.height * 0.19
                    ImageDraw.Draw(ground).ellipse(
                        (x_center - shadow_width, shadow_y - 8,
                         x_center + shadow_width, shadow_y + 8),
                        fill=118,
                    )
                    shadow = Image.new("RGBA", tile.size, (21, 21, 17))
                    shadow.putalpha(ground.filter(ImageFilter.GaussianBlur(5)))
                    tile.alpha_composite(shadow)
                    offset = (x_center - sprite.width // 2, baseline - sprite.height)
                    if theme == "classic" and side == "white":
                        silhouette = Image.new("L", tile.size)
                        silhouette.paste(sprite.getchannel("A"), offset)
                        outline = Image.new("RGBA", tile.size, (75, 50, 31))
                        outline.putalpha(silhouette.filter(ImageFilter.MaxFilter(5)).point(
                            lambda alpha: alpha * 0.44
                        ))
                        tile.alpha_composite(outline)
                    tile.alpha_composite(sprite, offset)
                    atlas.paste(tile, (column * TILE, row * TILE))
            # Write on the same filesystem so a failed render cannot truncate the checked-in atlas.
            assets = ROOT / "assets"
            with TemporaryDirectory(dir=assets) as staging:
                output = Path(staging) / f"{theme}.png"
                atlas.save(output, optimize=True)
                output.chmod(0o644)
                output.replace(assets / output.name)


def render_models(directory, themes):
    import bpy
    from mathutils import Vector

    def material(name, color, roughness, metallic=0, texture=0):
        mat = bpy.data.materials.new(name)
        mat.diffuse_color = (*color, 1)
        mat.use_nodes = True
        nodes = mat.node_tree.nodes
        links = mat.node_tree.links
        surface = nodes["Principled BSDF"]
        surface.inputs["Base Color"].default_value = (*color, 1)
        surface.inputs["Roughness"].default_value = roughness
        surface.inputs["Metallic"].default_value = metallic
        if texture:
            noise = nodes.new("ShaderNodeTexNoise")
            noise.inputs["Scale"].default_value = 16
            noise.inputs["Detail"].default_value = 2
            ramp = nodes.new("ShaderNodeValToRGB")
            for point, factor in zip(ramp.color_ramp.elements, (0.70, 1.20)):
                point.color = (*(min(1, component * factor) for component in color), 1)
            links.new(noise.outputs["Fac"], ramp.inputs["Fac"])
            links.new(ramp.outputs["Color"], surface.inputs["Base Color"])
            bump = nodes.new("ShaderNodeBump")
            bump.inputs["Strength"].default_value = texture
            bump.inputs["Distance"].default_value = 0.012
            links.new(noise.outputs["Fac"], bump.inputs["Height"])
            links.new(bump.outputs["Normal"], surface.inputs["Normal"])
        return mat

    def finish(obj, mat, bevel=0, smooth=False):
        obj.data.materials.append(mat)
        if smooth:
            for polygon in obj.data.polygons:
                polygon.use_smooth = True
        if bevel:
            edges = obj.modifiers.new("Rounded edges", "BEVEL")
            edges.width = bevel
            edges.segments = 3
            edges.harden_normals = True
            obj.modifiers.new("Weighted normals", "WEIGHTED_NORMAL")
        return obj

    def mesh(name, vertices, faces, mat, bevel=0, smooth=False):
        data = bpy.data.meshes.new(name)
        data.from_pydata(vertices, [], faces)
        data.update()
        obj = bpy.data.objects.new(name, data)
        bpy.context.collection.objects.link(obj)
        return finish(obj, mat, bevel, smooth)

    def box(name, loc, size, mat, bevel=0.025, rotation=0):
        bpy.ops.mesh.primitive_cube_add(size=1, location=loc)
        obj = bpy.context.object
        obj.name = name
        obj.scale = size
        bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
        obj.rotation_euler.z = rotation
        return finish(obj, mat, bevel)

    def rod(name, a, b, radius, mat, bevel=0.01, vertices=24):
        a, b = Vector(a), Vector(b)
        bpy.ops.mesh.primitive_cylinder_add(
            vertices=vertices, radius=radius, depth=(b - a).length, location=(a + b) / 2,
        )
        obj = bpy.context.object
        obj.name = name
        obj.rotation_euler = (b - a).to_track_quat("Z", "Y").to_euler()
        return finish(obj, mat, bevel, True)

    def ball(name, loc, scale, mat):
        bpy.ops.mesh.primitive_uv_sphere_add(segments=32, ring_count=16, radius=1, location=loc)
        obj = bpy.context.object
        obj.name = name
        obj.scale = scale
        return finish(obj, mat, smooth=True)

    def extrusion(name, points, low, high, mat, bevel, plane="xy"):
        coords = [(a, b, layer) if plane == "xy" else (layer, a, b)
                  for layer in (low, high) for a, b in points]
        count = len(points)
        faces = [tuple(reversed(range(count))), tuple(range(count, 2 * count))]
        faces.extend((i, (i + 1) % count, (i + 1) % count + count, i + count)
                     for i in range(count))
        return mesh(name, coords, faces, mat, bevel)

    def lathe(name, profile, mat):
        segments = 64
        vertices = [(radius * cos(i * 2 * pi / segments), radius * sin(i * 2 * pi / segments), z)
                    for radius, z in profile for i in range(segments)]
        faces = [tuple(reversed(range(segments)))]
        for row in range(len(profile) - 1):
            start = row * segments
            faces.extend((start + i, start + (i + 1) % segments,
                          start + segments + (i + 1) % segments, start + segments + i)
                         for i in range(segments))
        faces.append(tuple(range(len(vertices) - segments, len(vertices))))
        return mesh(name, vertices, faces, mat, smooth=True)

    def chamfered(width, length, y=0):
        w, l = width / 2, length / 2
        cut = min(w, l) * 0.28
        return [(-w, y - l + cut), (-w + cut, y - l), (w - cut, y - l),
                (w, y - l + cut), (w, y + l - cut), (w - cut, y + l),
                (-w + cut, y + l), (-w, y + l - cut)]

    def classic(piece, white):
        finish_color = (0.88, 0.72, 0.49) if white else (0.037, 0.028, 0.023)
        accent_color = (0.49, 0.29, 0.13) if white else (0.19, 0.105, 0.046)
        body = material("Polished maple" if white else "Ebonized walnut", finish_color, 0.26, texture=0.07)
        accent = material("Inlaid collar", accent_color, 0.27, 0.22)
        felt = material("Felt", (0.031, 0.039, 0.031), 0.82)
        base = {"pawn": 0.43, "knight": 0.49, "bishop": 0.49, "rook": 0.51,
                "queen": 0.52, "king": 0.54}[piece]
        lathe("Turned base", [(base * r, z) for r, z in (
            (0.93, 0.05), (0.99, 0.063), (1, 0.105), (0.99, 0.139),
            (0.92, 0.175), (0.82, 0.193), (0.83, 0.225), (0.85, 0.27),
            (0.81, 0.313), (0.69, 0.36), (0.64, 0.405))], body)
        rod("Felt ring", (0, 0, 0.025), (0, 0, 0.065), base * 0.92, felt)
        lathe("Base inlay", [(base * 0.96, 0.149), (base * 0.967, 0.157),
                             (base * 0.953, 0.17)], accent)
        if piece == "knight":
            lathe("Knight collar", [(0.31, 0.37), (0.34, 0.43), (0.31, 0.50)], body)
            silhouette = [(-0.29, 0.46), (0.32, 0.46), (0.32, 0.68), (0.25, 0.97),
                          (0.17, 1.24), (0.04, 1.45), (-0.07, 1.59), (-0.10, 1.73),
                          (-0.24, 1.60), (-0.33, 1.50), (-0.39, 1.40), (-0.57, 1.25),
                          (-0.61, 1.10), (-0.54, 1.02), (-0.40, 1.04), (-0.27, 1.13),
                          (-0.14, 1.14), (-0.14, 0.93), (-0.23, 0.72)]
            extrusion("Carved horse", silhouette, -0.183, 0.183, body, 0.049, "yz")
            mane = [(0.31, 0.53), (0.37, 0.70), (0.31, 1.03), (0.22, 1.27),
                    (0.12, 1.49), (-0.06, 1.61), (0.03, 1.44), (0.15, 1.19), (0.22, 0.86)]
            extrusion("Carved mane", mane, -0.131, 0.131, body, 0.026, "yz")
            for x in (-0.184, 0.184):
                ball("Horse eye", (x, -0.324, 1.37), (0.016, 0.046, 0.033), accent)
                ball("Nostril", (x * 0.94, -0.52, 1.14), (0.016, 0.04, 0.022), accent)
            return

        neck = {"pawn": 0.90, "bishop": 1.24, "rook": 1.02, "queen": 1.50, "king": 1.70}[piece]
        narrow = 0.225 if piece == "rook" else 0.135
        lathe("Turned body", [(base * 0.65, 0.36), (base * 0.62, 0.42), (base * 0.53, 0.50),
                              (narrow + 0.042, 0.61), (narrow, neck - 0.085),
                              (narrow + 0.035, neck - 0.048), (0.261, neck - 0.026),
                              (0.268, neck + 0.02), (0.25, neck + 0.075),
                              (0.198, neck + 0.099)], body)
        lathe("Collar inlay", [(0.246, neck - 0.020), (0.267, neck - 0.015),
                               (0.268, neck + 0.008)], accent)
        if piece == "pawn":
            ball("Pawn finial", (0, 0, neck + 0.26), (0.218, 0.218, 0.227), body)
        elif piece == "bishop":
            miter = lathe("Bishop miter", [(0.12, 1.31), (0.19, 1.35), (0.222, 1.41),
                                           (0.23, 1.49), (0.21, 1.61), (0.157, 1.71),
                                           (0.088, 1.80), (0.037, 1.85)], body)
            cutter = box("Miter cut", (0, -0.04, 1.64), (0.58, 0.079, 0.47), accent, 0)
            cutter.rotation_euler.x = -0.67
            modifier = miter.modifiers.new("Miter slit", "BOOLEAN")
            modifier.operation = "DIFFERENCE"
            modifier.object = cutter
            bpy.context.view_layer.objects.active = miter
            bpy.ops.object.modifier_apply(modifier=modifier.name)
            bpy.data.objects.remove(cutter, do_unlink=True)
            ball("Miter finial", (0, 0, 1.88), (0.075, 0.075, 0.068), body)
        elif piece == "rook":
            lathe("Battlement ring", [(0.22, 1.04), (0.25, 1.12), (0.32, 1.16),
                                       (0.333, 1.21), (0.333, 1.33), (0.207, 1.33),
                                       (0.207, 1.215), (0.19, 1.19)], body)
            for i in range(6):
                angle = i * pi / 3
                box("Merlon", (0.272 * cos(angle), 0.272 * sin(angle), 1.371),
                    (0.131, 0.156, 0.15), body, 0.02, angle)
        elif piece == "queen":
            lathe("Flared coronet", [(0.17, 1.55), (0.16, 1.65), (0.19, 1.73),
                                      (0.26, 1.82), (0.27, 1.88), (0.21, 1.88),
                                      (0.16, 1.80), (0.11, 1.70)], body)
            for i in range(8):
                angle = i * pi / 4
                a = (0.224 * cos(angle), 0.224 * sin(angle), 1.83)
                b = (0.28 * cos(angle), 0.28 * sin(angle), 1.99)
                rod("Coronet prong", a, b, 0.035, body)
                ball("Coronet pearl", b, (0.056, 0.056, 0.056), accent)
            ball("Royal orb", (0, 0, 1.97), (0.103, 0.103, 0.105), body)
        else:
            lathe("King's crown", [(0.185, 1.76), (0.169, 1.83), (0.20, 1.88), (0.23, 1.95),
                                   (0.227, 2.01), (0.185, 2.05), (0.109, 2.075)], body)
            box("Cross upright", (0, 0, 2.21), (0.115, 0.13, 0.32), body, 0.023)
            box("Cross beam", (0, 0, 2.23), (0.34, 0.13, 0.111), body, 0.02)

    def military(piece, white):
        armor = material("Sand armor" if white else "Forest armor",
                         (0.65, 0.48, 0.25) if white else (0.099, 0.19, 0.126), 0.43, 0.22, 0.22)
        trim = material("Auxiliary armor",
                        (0.32, 0.228, 0.132) if white else (0.052, 0.094, 0.067), 0.42, 0.25)
        stripe = material("Painted markings",
                          (0.99, 0.88, 0.65) if white else (0.48, 0.68, 0.51), 0.5)
        rubber = material("Rubber and dark steel", (0.030, 0.037, 0.038), 0.53, 0.16)
        alloy = material("Exposed steel", (0.18, 0.21, 0.20), 0.29, 0.66)
        glass = material("Canopy", (0.030, 0.12, 0.18), 0.16, 0.48)
        lamp = material("Headlamp", (0.96, 0.80, 0.49), 0.27, 0.32)

        def headlights(y, z, span):
            for x in (-span, span):
                box("Light housing", (x, y, z), (0.18, 0.12, 0.13), trim, 0.025)
                box("Headlamp lens", (x, y - 0.062, z + 0.012), (0.102, 0.023, 0.066), lamp, 0.008)

        def wheel(x, y, z, radius):
            rod("Tire", (x - 0.115, y, z), (x + 0.115, y, z), radius, rubber)
            outer = x + (0.118 if x > 0 else -0.118)
            rod("Wheel hub", (outer - 0.013, y, z), (outer + 0.013, y, z), radius * 0.52, alloy)
            rod("Hub cap", (outer - 0.021, y, z), (outer + 0.021, y, z), radius * 0.22, trim)

        def track(x):
            polygon = [(1.0 + 0.27 * cos(i * pi / 8), 0.275 + 0.216 * sin(i * pi / 8))
                       for i in range(-4, 5)]
            polygon += [(-1.0 + 0.27 * cos(i * pi / 8), 0.275 + 0.216 * sin(i * pi / 8))
                        for i in range(4, 13)]
            extrusion("Continuous tread", polygon, x - 0.135, x + 0.135, rubber, 0.025, "yz")
            for y in (-0.97, -0.60, -0.21, 0.19, 0.58, 0.97):
                wheel(x * 1.048, y, 0.274, 0.168)
            for i in range(-6, 7):
                box("Tread cleat", (x, i * 0.17, 0.489), (0.283, 0.088, 0.033), alloy, 0.008)

        if piece == "pawn":
            for x in (-0.51, 0.51):
                for y in (-0.76, 0.0, 0.76):
                    wheel(x, y, 0.28, 0.237)
            extrusion("Scout hull", chamfered(0.96, 2.00), 0.28, 0.67, armor, 0.07)
            extrusion("Scout cabin", chamfered(0.79, 1.06, 0.23), 0.56, 0.94, armor, 0.08)
            box("Armored windscreen", (0, -0.31, 0.806), (0.56, 0.045, 0.155), glass, 0.029)
            box("Windscreen divider", (0, -0.34, 0.813), (0.055, 0.044, 0.171), armor, 0.008)
            for x in (-0.407, 0.407):
                box("Side glass", (x, 0.05, 0.81), (0.037, 0.39, 0.142), glass)
                box("Side step", (x * 1.25, 0.07, 0.46), (0.145, 0.40, 0.070), alloy)
            box("Bonnet", (0, -0.62, 0.70), (0.58, 0.46, 0.08), trim, 0.025)
            for y in (-0.77, -0.69, -0.61, -0.53):
                box("Bonnet vent", (0.0, y, 0.748), (0.29, 0.025, 0.023), rubber, 0.007)
            headlights(-0.97, 0.53, 0.345)
            rod("Whip aerial", (0.29, 0.62, 0.89), (0.31, 0.76, 1.36), 0.013, rubber)
            return

        if piece in ("rook", "king"):
            for x in (-0.63, 0.63):
                track(x)
                box("Tread guard", (x, 0, 0.518), (0.34, 2.49, 0.10), armor)
                for y in (-0.66, -0.21, 0.24, 0.69):
                    box("Skirt panel", (x * 1.22, y, 0.504), (0.06, 0.41, 0.21), trim)
            extrusion("Armored hull", chamfered(1.24, 2.46), 0.26, 0.73, armor, 0.085)
            box("Front glacis", (0, -0.93, 0.69), (0.92, 0.34, 0.12), trim, 0.045)
            headlights(-1.17, 0.59, 0.49)
            for y in (0.84, 0.93, 1.02):
                box("Engine cover vent", (0.0, y, 0.744), (0.78, 0.036, 0.022), rubber, 0.008)
            if piece == "rook":
                rod("Turret ring", (0, 0.12, 0.70), (0, 0.12, 0.82), 0.52, alloy)
                extrusion("Cast turret", chamfered(1.12, 1.15, 0.12), 0.79, 1.17, armor, 0.085)
                box("Mantlet", (0, -0.46, 0.995), (0.40, 0.24, 0.24), trim, 0.053)
                rod("Barrel", (0, -0.51, 1.01), (0, -1.91, 1.06), 0.075, armor)
                rod("Barrel sleeve", (0, -0.65, 1.017), (0, -1.19, 1.036), 0.103, trim)
                rod("Muzzle brake", (0, -1.76, 1.05), (0, -2.02, 1.061), 0.095, alloy)
                rod("Bore", (0, -2.02, 1.061), (0, -2.031, 1.061), 0.051, rubber)
                rod("Hatch", (0.31, 0.19, 1.159), (0.31, 0.19, 1.229), 0.175, trim)
                box("Optics", (-0.32, -0.07, 1.181), (0.26, 0.23, 0.16), alloy)
                box("Marking", (0.36, 0.34, 1.178), (0.26, 0.066, 0.013), stripe, 0.006)
            else:
                extrusion("Command cabin", chamfered(1.10, 1.35, 0.10), 0.67, 1.14, armor, 0.075)
                for x in (-0.3, 0, 0.3):
                    box("Cabin window", (x, -0.575, 0.995), (0.228, 0.042, 0.14), glass, 0.025)
                for x in (-0.554, 0.554):
                    box("Side command panel", (x, 0.28, 0.93), (0.022, 0.47, 0.145), trim)
                    box("Recognition stripe", (x * 1.03, 0.26, 0.955), (0.028, 0.32, 0.056), stripe, 0.01)
                rod("Radar mount", (0, 0.34, 1.11), (0, 0.34, 1.51), 0.12, alloy)
                box("Radar array", (0, 0.34, 1.65), (1.03, 0.13, 0.49), trim, 0.055, -0.28)
                for z in (1.53, 1.66, 1.79):
                    box("Radar slats", (-0.022, 0.27, z), (0.88, 0.059, 0.031), stripe, 0.01, -0.28)
                for x in (-0.48, 0.48):
                    rod("Command antenna", (x, 0.79, 1.08), (x * 1.18, 0.91, 1.89), 0.017, rubber)
            return

        if piece == "bishop":
            ball("Helicopter fuselage", (0, -0.31, 0.70), (0.43, 0.81, 0.39), armor)
            ball("Canopy", (0, -0.73, 0.84), (0.349, 0.45, 0.277), glass)
            box("Engine housing", (0, 0.23, 0.96), (0.52, 0.65, 0.30), armor, 0.10)
            rod("Canopy spine", (0, -1.08, 0.72), (0, -0.62, 1.089), 0.039, armor)
            rod("Tail boom", (0, 0.23, 0.71), (0, 1.38, 0.92), 0.122, armor)
            extrusion("Tail fin", [(0.98, 0.81), (1.56, 0.82), (1.45, 1.36), (1.25, 1.30)],
                      -0.052, 0.052, trim, 0.016, "yz")
            for x in (-0.37, 0.37):
                rod("Landing strut", (x * 0.49, -0.10, 0.54), (x, -0.10, 0.22), 0.044, alloy)
                rod("Landing skid", (x, -0.84, 0.22), (x, 0.55, 0.22), 0.043, rubber)
                rod("Skid tip", (x, -0.84, 0.22), (x, -0.97, 0.31), 0.043, rubber)
                box("Side nacelle", (x, 0.07, 0.75), (0.245, 0.45, 0.265), trim, 0.058)
            rod("Rotor mast", (0, 0.07, 1.00), (0, 0.07, 1.36), 0.06, alloy)
            for angle in (pi / 7, pi / 7 + pi / 2):
                box("Rotor blades", (0, 0.07, 1.35), (2.73, 0.11, 0.035), rubber, 0.015, angle)
                for end in (-1, 1):
                    box("Rotor tip", (end * 1.28 * cos(angle), 0.07 + end * 1.28 * sin(angle), 1.37),
                        (0.14, 0.10, 0.026), stripe, 0.009, angle)
            for angle in (-pi / 5, pi / 5):
                rotor = box("Tail rotor", (0.09, 1.36, 1.04), (0.036, 0.057, 0.55), alloy)
                rotor.rotation_euler.x = angle
            return

        if piece == "knight":
            wings = [(0, -0.81), (0.27, -0.48), (1.23, 0.48), (1.18, 0.79),
                     (0.49, 0.66), (0.22, 1.18), (-0.22, 1.18), (-0.49, 0.66),
                     (-1.18, 0.79), (-1.23, 0.48), (-0.27, -0.48)]
            extrusion("Swept fighter wings", wings, 0.47, 0.60, armor, 0.037)
            hull = [(0, -1.55), (0.15, -1.22), (0.27, -0.58), (0.39, 0.4),
                    (0.29, 1.05), (-0.29, 1.05), (-0.39, 0.4), (-0.27, -0.58), (-0.15, -1.22)]
            extrusion("Fighter fuselage", hull, 0.43, 0.72, armor, 0.076)
            ball("Bubble canopy", (0, -0.62, 0.733), (0.187, 0.37, 0.147), glass)
            for x in (-0.22, 0.22):
                rod("Jet nozzle", (x, 0.75, 0.58), (x, 1.16, 0.58), 0.125, alloy)
                rod("Nozzle outlet", (x, 1.15, 0.58), (x, 1.167, 0.58), 0.092, rubber)
                extrusion("Vertical stabilizer", [(0.28, 0.71), (1.03, 0.71),
                                                   (0.98, 1.18), (0.72, 1.15)],
                          x - 0.036, x + 0.036, trim, 0.016, "yz")
                box("Wing marking", (x * 4, 0.46, 0.61), (0.096, 0.25, 0.025), stripe, 0.009)
        else:
            wings = [(0, -1.27), (0.49, -0.91), (1.77, 0.27), (1.57, 0.66),
                     (1.07, 0.51), (0.83, 0.84), (0.52, 0.72), (0.37, 1.04),
                     (0, 0.92), (-0.37, 1.04), (-0.52, 0.72), (-0.83, 0.84),
                     (-1.07, 0.51), (-1.57, 0.66), (-1.77, 0.27), (-0.49, -0.91)]
            extrusion("Flying wing airframe", wings, 0.39, 0.57, armor, 0.042)
            ball("Raised central fuselage", (0, -0.18, 0.54), (0.42, 1.00, 0.23), armor)
            ball("Bomber cockpit", (0, -0.70, 0.71), (0.217, 0.32, 0.105), glass)
            rod("Cockpit frame", (0, -0.94, 0.752), (0, -0.47, 0.805), 0.021, armor)
            for x in (-1, 1):
                for ratio in (0.40, 0.66):
                    box("Engine intake", (x * ratio, -0.31 + ratio * 0.47, 0.618),
                        (0.19, 0.34, 0.12), trim, 0.036)
                    box("Inlet interior", (x * ratio, -0.481 + ratio * 0.47, 0.627),
                        (0.11, 0.023, 0.054), rubber, 0.009)
                    box("Exhaust shielding", (x * ratio, 0.56, 0.568),
                        (0.18, 0.40, 0.079), alloy, 0.025)
                box("Wing marking", (x * 1.27, 0.31, 0.58), (0.085, 0.31, 0.021), stripe, 0.008)

    def robots(piece, white):
        ceramic = material("Ceramic armor", (0.78, 0.87, 0.97) if white else (0.17, 0.077, 0.31),
                           0.28, 0.19, 0.08)
        enamel = material("Enamel panels", (0.055, 0.24, 0.56) if white else (0.47, 0.17, 0.60),
                          0.29, 0.31)
        frame = material("Titanium frame", (0.053, 0.069, 0.10), 0.37, 0.51)
        hardware = material("Machined joints", (0.27, 0.33, 0.43), 0.32, 0.65)
        trim = material("Metallic trim", (1.0, 0.58, 0.15) if white else (0.67, 0.32, 0.88),
                        0.27, 0.36)
        light_color = (0.07, 0.84, 1.0) if white else (1.0, 0.13, 0.65)
        emitter = material("Energy emitters", light_color, 0.26, 0.11)
        surface = emitter.node_tree.nodes["Principled BSDF"]
        surface.inputs["Emission Color"].default_value = (*light_color, 1)
        surface.inputs["Emission Strength"].default_value = 1.25

        def shell(name, loc, lower, upper, height, mat, bevel=0.025):
            x, y, z = loc
            vertices = [(x + a, y + b, z + h)
                        for (width, depth), h in ((lower, -height / 2), (upper, height / 2))
                        for a, b in chamfered(width, depth)]
            faces = [tuple(reversed(range(8))), tuple(range(8, 16))]
            faces += [(i, (i + 1) % 8, (i + 1) % 8 + 8, i + 8) for i in range(8)]
            return mesh(name, vertices, faces, mat, bevel)

        def blade(name, points, y, thickness, mat):
            vertices = [(x, layer, z) for layer in (y - thickness / 2, y + thickness / 2)
                        for x, z in points]
            count = len(points)
            faces = [tuple(range(count)), tuple(reversed(range(count, 2 * count)))]
            faces += [(i + count, (i + 1) % count + count, (i + 1) % count, i)
                      for i in range(count)]
            return mesh(name, vertices, faces, mat, 0.012)

        broad = 1.22 if piece == "rook" else 1.0
        for side in (-1, 1):
            x = side * 0.27
            y = -0.09 if side == 1 else 0.055
            shell("Armored boot", (x, y - 0.125, 0.15), (0.32, 0.57), (0.26, 0.47), 0.19, enamel)
            box("Toe cap", (x, y - 0.34, 0.147), (0.22, 0.15, 0.085), ceramic)
            box("Armored sole", (x, y - 0.12, 0.065), (0.315, 0.55, 0.076), frame)
            rod("Lower leg strut", (x, y, 0.24), (x * 0.88, -0.052, 0.63), 0.103, hardware)
            shell("Shin armor", (x, y - 0.048, 0.411), (0.238, 0.27), (0.31, 0.31), 0.35, ceramic)
            box("Shin accent", (x, y - 0.196, 0.375), (0.10, 0.032, 0.145), enamel, 0.013)
            rod("Knee joint", (x - 0.14, -0.073, 0.65), (x + 0.14, -0.073, 0.65), 0.090, frame)
            shell("Knee shield", (x, -0.18, 0.679), (0.15, 0.09), (0.24, 0.12), 0.151, enamel, 0.02)
            shell("Thigh", (side * 0.225, 0.026, 0.825), (0.237, 0.275), (0.268, 0.28), 0.31, ceramic)
            shell("Waist skirt", (side * 0.185, -0.187, 0.997), (0.28, 0.15), (0.21, 0.12), 0.24, enamel)

            shoulder_x = side * 0.495 * broad
            elbow = (side * 0.546 * broad, 0.02 if side == 1 else 0.055, 1.25)
            fist = (side * 0.578 * broad, -0.15 if side == 1 else -0.02, 0.99)
            rod("Shoulder joint", (side * 0.28, 0.025, 1.515), (shoulder_x, 0.025, 1.515), 0.115, frame)
            shell("Shoulder armor", (shoulder_x, 0.026, 1.535), (0.27, 0.34), (0.43 * broad, 0.39),
                  0.255, ceramic)
            box("Shoulder insignia", (shoulder_x, -0.167, 1.56), (0.154, 0.023, 0.071), enamel, 0.012)
            rod("Elbow linkage", (shoulder_x, 0.021, 1.51), elbow, 0.075, hardware)
            shell("Armored gauntlet", (fist[0], (fist[1] + elbow[1]) / 2, 1.135),
                  (0.245, 0.24), (0.19, 0.20), 0.27, ceramic)
            box("Wrist light", (fist[0], -0.22, 1.09), (0.12, 0.024, 0.048), emitter, 0.009)
            box("Manipulator", fist, (0.158, 0.169, 0.14), frame, 0.032)

        shell("Waist chassis", (0, 0.0, 1.03), (0.59, 0.38), (0.46, 0.34), 0.24, frame)
        shell("Abdominal armor", (0, -0.028, 1.22), (0.47, 0.32), (0.51, 0.38), 0.25, enamel)
        shell("Breastplate", (0, 0.013, 1.49), (0.47, 0.40), (0.73 * broad, 0.47), 0.33, ceramic, 0.042)
        shell("Chest panel", (0, -0.235, 1.475), (0.36, 0.12), (0.58 * broad, 0.14), 0.216, enamel)
        for x in (-0.18, 0.18):
            box("Chest vent panel", (x, -0.304, 1.492), (0.111, 0.032, 0.109), frame, 0.014)
            for z in (1.462, 1.491, 1.520):
                box("Vent grille", (x, -0.329, z), (0.068, 0.018, 0.014), trim, 0.004)
        box("Chest reactor", (0, -0.326, 1.478), (0.099, 0.055, 0.099), emitter, 0.014, pi / 4)
        box("Power pack", (0, 0.283, 1.426), (0.48, 0.28, 0.56), frame, 0.045)

        rod("Neck bearing", (0, 0, 1.63), (0, 0, 1.79), 0.094, hardware)
        shell("Helmet shell", (0, -0.012, 1.896), (0.30, 0.265), (0.34, 0.32), 0.31, ceramic, 0.035)
        box("Helmet brow", (0, -0.181, 1.941), (0.292, 0.074, 0.066), enamel)
        box("Visor recess", (0, -0.171, 1.888), (0.263, 0.07, 0.088), frame, 0.018)
        box("Illuminated visor", (0, -0.215, 1.899), (0.22, 0.029, 0.037), emitter, 0.01)
        for x in (-0.145, 0.145):
            shell("Cheek armor", (x, -0.14, 1.837), (0.10, 0.116), (0.084, 0.108), 0.142, ceramic)
            box("Helmet hinge", (x * 1.23, 0.016, 1.885), (0.075, 0.15, 0.148), enamel)
        box("Chin guard", (0, -0.16, 1.778), (0.151, 0.13, 0.073), enamel, 0.017)

        if piece == "pawn":
            box("Scout antenna", (0.20, 0.043, 1.991), (0.053, 0.077, 0.216), enamel, 0.013)
            box("Antenna light", (0.20, 0.040, 2.10), (0.049, 0.06, 0.03), emitter, 0.008)
        elif piece == "knight":
            for side in (-1, 1):
                pts = [(side * x, z) for x, z in ((0.22, 1.38), (0.83, 1.81), (0.95, 2.25),
                                                 (0.64, 2.14), (0.25, 1.74))]
                blade("Swept jump fin", pts, 0.28, 0.15, enamel)
                rod("Jump thruster", (side * 0.42, 0.28, 1.29),
                    (side * 0.56, 0.32, 1.89), 0.113, ceramic)
                rod("Thruster light", (side * 0.42, 0.28, 1.27),
                    (side * 0.423, 0.28, 1.296), 0.080, emitter)
            box("Helmet speed fin", (0, 0.042, 2.075), (0.123, 0.234, 0.16), ceramic, 0.024)
        elif piece == "bishop":
            rod("Signal staff", (0.66, -0.24, 0.49), (0.66, -0.24, 2.23), 0.044, hardware)
            rod("Staff grip", (0.66, -0.24, 0.86), (0.66, -0.24, 1.10), 0.073, frame)
            beacon = [(0.66, 2.49), (0.79, 2.29), (0.67, 2.08), (0.52, 2.28)]
            blade("Signal beacon housing", beacon, -0.24, 0.112, enamel)
            blade("Signal beacon", [(0.66, 2.42), (0.73, 2.29), (0.66, 2.17), (0.59, 2.28)],
                  -0.306, 0.036, emitter)
            for side in (-1, 1):
                rod("Slender helmet antenna", (side * 0.155, 0.025, 1.96),
                    (side * 0.228, 0.065, 2.26), 0.024, trim)
        elif piece == "rook":
            for side in (-1, 1):
                x = side * 0.70
                shell("Tower shield", (x, 0.018, 1.68), (0.35, 0.39), (0.37, 0.48), 0.72, ceramic, 0.045)
                box("Tower shield inset", (x, -0.225, 1.70), (0.227, 0.056, 0.497), enamel, 0.029)
                box("Shield stripe", (x, -0.260, 1.75), (0.131, 0.022, 0.067), emitter, 0.013)
                box("Tower top", (x, 0.04, 2.087), (0.31, 0.36, 0.144), frame, 0.025)
            shell("Forward barricade", (0.18, -0.365, 1.23),
                  (0.50, 0.085), (0.61, 0.098), 0.48, enamel, 0.034)
        elif piece == "queen":
            for side in (-1, 1):
                for i in range(3):
                    points = [(side * x, z) for x, z in ((0.28, 1.37 + i * 0.13),
                              (1.05 - i * 0.08, 1.55 + i * 0.41), (0.93 - i * 0.07, 1.33 + i * 0.39),
                              (0.35, 1.19 + i * 0.13))]
                    blade("Articulated wing vane", points, 0.33 + i * 0.046, 0.078,
                          ceramic if i != 1 else enamel)
                rod("Wing spar", (side * 0.20, 0.34, 1.301), (side * 0.77, 0.41, 1.87), 0.074, trim)
                rod("Diadem fin", (side * 0.081, -0.134, 2.00),
                    (side * 0.168, -0.147, 2.22), 0.036, trim)
        else:
            shell("Command crown base", (0, -0.016, 2.055),
                  (0.37, 0.29), (0.32, 0.25), 0.13, enamel)
            for side in (-1, 1):
                crest = [(side * x, z) for x, z in ((0.038, 2.00), (0.28, 2.33),
                                                    (0.244, 2.10), (0.107, 1.995))]
                blade("Command crest", crest, -0.193, 0.067, trim)
                rod("Command aerial", (side * 0.30, 0.32, 1.57),
                    (side * 0.32, 0.37, 2.34), 0.027, hardware)
                ball("Aerial beacon", (side * 0.32, 0.37, 2.34), (0.046, 0.046, 0.046), emitter)
                box("Officer epaulet", (side * 0.50, -0.09, 1.69), (0.33, 0.30, 0.099), trim, 0.024)
            box("Forehead sensor", (0, -0.227, 2.073), (0.079, 0.044, 0.123), emitter, 0.01)

    def studio(theme):
        scene = bpy.context.scene
        scene.render.engine = "CYCLES"
        scene.cycles.samples = 64 if theme == "robots" else 48
        scene.cycles.use_denoising = False
        scene.cycles.max_bounces = 5
        scene.render.resolution_x = 260
        scene.render.resolution_y = 260
        scene.render.resolution_percentage = 100
        scene.render.image_settings.color_mode = "RGBA"
        scene.render.film_transparent = True
        scene.view_settings.view_transform = "AgX"
        scene.world = bpy.data.worlds.new("Studio world")
        scene.world.use_nodes = True
        scene.world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.27, 0.30, 0.36, 1)
        scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.47

        def point(obj, target):
            obj.rotation_euler = (Vector(target) - obj.location).to_track_quat("-Z", "Y").to_euler()

        if theme == "robots":
            camera, target, framing = (3.0, -8.0, 3.55), (0, 0, 1.24), 3.08
        elif theme == "classic":
            camera, target, framing = (4.3, -7.7, 4.4), (0, 0, 1.22), 3.10
        else:
            camera, target, framing = (4.8, -7.6, 5.6), (0, 0, 0.83), 4.38
        bpy.ops.object.camera_add(location=camera)
        scene.camera = bpy.context.object
        scene.camera.data.type = "ORTHO"
        scene.camera.data.ortho_scale = framing
        point(scene.camera, target)
        for name, position, strength, size, tint in (
            ("Key", (-3.0, -4.5, 6.5), 570, 3.75, (1.0, 0.89, 0.73)),
            ("Fill", (4.2, -1.2, 2.8), 205, 4.3, (0.73, 0.83, 1.0)),
            ("Rim", (1.4, 4.5, 5.2), 680, 3.1, (1.0, 0.94, 0.82)),
        ):
            bpy.ops.object.light_add(type="AREA", location=position)
            light = bpy.context.object
            light.name = name
            light.data.energy = strength
            light.data.shape = "DISK"
            light.data.size = size
            light.data.color = tint
            point(light, target)
        return scene

    for theme in themes:
        create = {"military": military, "classic": classic, "robots": robots}[theme]
        bpy.ops.wm.read_factory_settings(use_empty=True)
        scene = studio(theme)
        for piece in PIECES:
            for side in SIDES:
                create(piece, side == "white")
                scene.render.filepath = str(Path(directory) / f"{theme}-{side}-{piece}.png")
                bpy.ops.render.render(write_still=True)
                for obj in tuple(scene.objects):
                    if obj.type == "MESH":
                        bpy.data.objects.remove(obj, do_unlink=True)


if __name__ == "__main__":
    if "--" in sys.argv:
        directory, *themes = sys.argv[sys.argv.index("--") + 1:]
        render_models(directory, themes)
    else:
        themes = sys.argv[1:] or THEMES
        if any(theme not in THEMES for theme in themes):
            sys.exit("Choose a theme: military, classic, or robots.")
        build_atlases(themes)
