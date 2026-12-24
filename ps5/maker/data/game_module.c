/* The game's code as a file of its own (<program id>.ps5.prx, 05-game-module.sh), made by the player from their own
 * game: the app (entry.c) loads it with sceKernelLoadStartModule, which calls _init with the app's argument, and _init
 * hands the recompiler's tables over there. So the app itself holds no game code. */
#include <stddef.h>
#include <stdint.h>
#include "game_module.h"

extern const uint32_t recomp_abi, recomp_generation, recomp_entry_count, recomp_module_count;
extern const unsigned char recomp_entries[], recomp_modules[], recomp_origins[];

int getpid(void); /* so the file needs libkernel, as every library does */

int _init(size_t size, void *argument)
{
    struct game_code *to = argument;
    if (size != sizeof *to || !to || to->magic != GAME_CODE_MAGIC) return -1;
    if (!getpid()) return -2;
    to->program_id = GAME_ID;
    to->entries = recomp_entries; to->modules = recomp_modules; to->origins = recomp_origins;
    to->abi = recomp_abi; to->generation = recomp_generation;
    to->entry_count = recomp_entry_count; to->module_count = recomp_module_count;
    to->magic = GAME_CODE_GIVEN;
    return 0;
}

int _fini(size_t size, void *argument) { (void)size; (void)argument; return 0; }
