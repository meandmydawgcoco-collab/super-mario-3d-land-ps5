/* The recompiler's tables when the game's code isn't linked in (an app built without the player's game): none, and
 * abi 0 says so. 03-link.sh links this instead of ps5/out/game-code-<game>/code/librecomp.a when there's none. */
#include <stdint.h>
const uint32_t recomp_abi = 0, recomp_generation = 0, recomp_entry_count = 0, recomp_module_count = 0;
const unsigned char recomp_entries[1], recomp_modules[1], recomp_origins[1];
