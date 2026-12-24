/* what the app (entry.c) and the game's code file (game_module.c) pass between them */
#pragma once
#include <stdint.h>
#define GAME_CODE_MAGIC 0x31454D41475A4BULL /* asked for */
#define GAME_CODE_GIVEN 0x32454D41475A4BULL /* filled in */
#define GAME_FILE_END 0x31454D4147355350ULL /* "PS5GAME1": then the length before it and a checksum of that */
struct game_code {
    uint64_t magic, program_id; /* program_id: the game the code is from */
    const void *entries, *modules, *origins;
    uint32_t abi, generation, entry_count, module_count;
};
