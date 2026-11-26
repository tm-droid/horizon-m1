# S2: Java 26.3 baseline backend on M1: OpenGL or Vulkan? (2026-11-26, web)

Answer: OpenGL for both Java arms (vanilla, Sodium stack); a vanilla-Vulkan arm is optional, labelled side arm only.
- 26.2 release (2026-06-16) and 26.3: "Default" = OpenGL; Vulkan experimental opt-in (minecraft.wiki Java_Edition_26.2; 26.3 default per
  endgametools.com/en/minecraft/news/minecraft-vulkan, secondary). 26.4 Snapshot 1 (2026-09-22) makes Default = Vulkan (endgametools + industry.co.id, medium).
  "Default = Prefer Vulkan" held only in 26.2-snapshot-1.
- macOS Vulkan = MoltenVK. M1 numbers: none reproducible. Anecdotes say Vulkan slower on base M1/M2 (minecraftforum 3226638, low);
  Pure Metal mod page MoltenVK 35.7 ms vs OpenGL+Sodium 22.7 ms (unnamed chip, low). Beebom gains are on an RTX 4060, not Mac.
- Sodium >= 0.9.0 (mc26.2) renders via Blaze3D, works on either backend (newreleases.io sodium mc26.2-0.9.0); 0.9.3 changelog silent on Vulkan.
  ImmediatelyFast 26.2 build says Vulkan-compatible (medium). Iris: no shaders on Vulkan (not in our stack).
- Our perf_bench forces preferredGraphicsBackend:"opengl" (JAVA_OPTIONS) = the shipped 26.3 default -> fair. Recheck when moving to 26.4.
