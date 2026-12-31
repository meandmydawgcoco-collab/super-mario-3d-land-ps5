/* PS5 entry for the Zakuro ports (Sticker Star PC Remastered, Dream Team PC).
 * Built with the ps5-payload-dev SDK and linked with libzakuro_core.a (Rust, x86_64-unknown-freebsd,
 * -Zbuild-std, no ELF thread-locals). The DualSense, audio and start-up parts are adapted from
 * KongaTime/Kid-Icarus-Uprising-PS5-Port kiu/ps5/entry.c (MIT License).
 *
 * The app folder (/app0, which RecompStore installs into /data/homebrew/<title id>) holds the player's own
 * files, never shipped with the app:
 *   game.3ds / .cci / .cia     their decrypted game
 *   update.cia                 its update, when they have it
 *   <program id>.ps5.prx       the game's PS5 file, made on their PC from their own game */
#include <dirent.h>
#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <strings.h>
#include <sys/stat.h>
#include <time.h>
#include <fcntl.h>
#include <stdlib.h>
#include <unistd.h>
#include "game_module.h"


#ifndef ZAKURO_PS5_TITLE_ID
#define ZAKURO_PS5_TITLE_ID "PPSA93160"
#endif
#define APP "/app0"

extern int zakuro_ps5_main(const char *game, const char *update, const char *code, const char *data_dir);

/* ---- what Rust's FreeBSD std expects and the SDK doesn't have ---- */

struct dl_phdr_info;
int dl_iterate_phdr(int (*callback)(struct dl_phdr_info *, size_t, void *), void *data)
{
    (void)callback; (void)data;
    return 0;   /* no module list: backtraces go unsymbolized */
}

/* Hard links: the PS5 has no linkat, so the import is left at 0 and calling it crashes (the mod loader links its
 * files into place). Saying "not supported" makes it copy them instead. */
__attribute__((visibility("hidden"))) int linkat(int from_dir, const char *from, int to_dir, const char *to, int flags)
{
    (void)from_dir; (void)from; (void)to_dir; (void)to; (void)flags;
    errno = ENOTSUP;
    return -1;
}

/* Rust names its threads with pthread_setname_np. PS5_Vulkan's SDK fork has a stub for it, but the PS5 (13.20 at
 * least) doesn't: the import is left at address 0 and the first named thread crashes the app. So the app has its own. */
__attribute__((visibility("hidden"))) int pthread_setname_np(pthread_t thread, const char *name)
{
    (void)thread; (void)name;
    return ENOSYS;
}

/* Rust's FreeBSD target and the SDK disagree on struct stat: only fixed-width fields cross */
int zakuro_ps5_path_info(const char *path, uint64_t *size)
{
    struct stat info;
    if (stat(path, &info) != 0) return 0;
    *size = info.st_size < 0 ? 0 : (uint64_t)info.st_size;
    if (S_ISREG(info.st_mode)) return 1;
    if (S_ISDIR(info.st_mode)) return 2;
    return 3;
}

/* ---- file details and folder listings in the layout Rust reads ----
 * Rust's FreeBSD std reads FreeBSD 12's struct stat and struct dirent; the PS5 hands out FreeBSD 11's (32-bit inode
 * numbers, a 16-bit link count, no padding). So the size and type of a file read back wrong, and an existing folder
 * looks like none: saves couldn't be made ("Operation not permitted"), nor the pipeline cache ("File exists").
 * 03-link.sh renames the Rust library's stat, lstat, fstat and readdir to these, which translate. */

struct zakuro_stat12 {
    uint64_t st_dev, st_ino, st_nlink;
    uint16_t st_mode; int16_t pad0;
    uint32_t st_uid, st_gid; int32_t pad1;
    uint64_t st_rdev;
    struct timespec st_atim, st_mtim, st_ctim, st_birthtim;
    int64_t st_size, st_blocks;
    int32_t st_blksize; uint32_t st_flags;
    uint64_t st_gen;
    uint64_t spare[10];
};
_Static_assert(sizeof(struct zakuro_stat12) == 224, "FreeBSD 12's struct stat is 224 bytes");

static void stat12(const struct stat *from, struct zakuro_stat12 *to)
{
    memset(to, 0, sizeof *to);
    to->st_dev = from->st_dev; to->st_ino = from->st_ino; to->st_nlink = from->st_nlink;
    to->st_mode = from->st_mode; to->st_uid = from->st_uid; to->st_gid = from->st_gid;
    to->st_rdev = from->st_rdev;
    to->st_atim = from->st_atim; to->st_mtim = from->st_mtim; to->st_ctim = from->st_ctim;
    to->st_birthtim = from->st_birthtim;
    to->st_size = from->st_size; to->st_blocks = from->st_blocks;
    to->st_blksize = from->st_blksize; to->st_flags = from->st_flags; to->st_gen = from->st_gen;
}

int zakuro_stat12_stat(const char *path, struct zakuro_stat12 *out)
{
    struct stat info;
    int result = stat(path, &info);
    if (result == 0) stat12(&info, out);
    return result;
}

int zakuro_stat12_lstat(const char *path, struct zakuro_stat12 *out)
{
    struct stat info;
    int result = lstat(path, &info);
    if (result == 0) stat12(&info, out);
    return result;
}

int zakuro_stat12_fstat(int fd, struct zakuro_stat12 *out)
{
    struct stat info;
    int result = fstat(fd, &info);
    if (result == 0) stat12(&info, out);
    return result;
}

struct zakuro_dirent12 {
    uint64_t d_fileno; int64_t d_off;
    uint16_t d_reclen; uint8_t d_type, d_pad0; uint16_t d_namlen, d_pad1;
    char d_name[256];
};

/* readdir's answer lasts till the next call on that folder, and Rust copies the name out at once: a ring of
 * entries is enough for threads listing folders at the same time (there's no thread-local storage here) */
struct dirent *readdir(DIR *folder);
struct zakuro_dirent12 *zakuro_dirent12_readdir(DIR *folder)
{
    static struct zakuro_dirent12 ring[32];
    static unsigned next;
    struct dirent *entry = readdir(folder);
    if (!entry) return NULL;
    struct zakuro_dirent12 *out = &ring[__atomic_fetch_add(&next, 1, __ATOMIC_RELAXED) % 32];
    memset(out, 0, offsetof(struct zakuro_dirent12, d_name));
    out->d_fileno = entry->d_fileno;
    out->d_type = entry->d_type;
    size_t length = strnlen(entry->d_name, sizeof out->d_name - 1);
    memcpy(out->d_name, entry->d_name, length);
    out->d_name[length] = 0;
    out->d_namlen = (uint16_t)length;
    out->d_reclen = (uint16_t)sizeof *out;
    return out;
}

/* ---- the game's own code, recompiled and linked in (03-link.sh), or no-game-code.c's empty tables ---- */
extern const uint32_t recomp_abi, recomp_generation, recomp_entry_count, recomp_module_count;
extern const unsigned char recomp_entries[], recomp_modules[], recomp_origins[];

static struct game_code from_file;
int zakuro_ps5_game_code(uint32_t *abi, const void **entries, uint32_t *count, const void **modules,
                         uint32_t *module_count, uint32_t *generation, const void **origins)
{
    if (from_file.magic == GAME_CODE_GIVEN) {
        *abi = from_file.abi; *entries = from_file.entries; *count = from_file.entry_count;
        *modules = from_file.modules; *module_count = from_file.module_count;
        *generation = from_file.generation; *origins = from_file.origins;
        return *abi != 0;
    }
    *abi = recomp_abi; *entries = recomp_entries; *count = recomp_entry_count;
    *modules = recomp_modules; *module_count = recomp_module_count;
    *generation = recomp_generation; *origins = recomp_origins;
    return recomp_abi != 0;
}

/* which game the separate code file is from; 0 when the code is built in */
uint64_t zakuro_ps5_game_code_id(void) { return from_file.magic == GAME_CODE_GIVEN ? from_file.program_id : 0; }

/* ---- the log, beside the game ---- */

/* each line goes straight to storage (fsync), so it outlives a crash; to the app folder, or to
 * the next of these when that can't be written */
static const char *const log_paths[] = {
    APP "/zakuro-ps5-log.txt",
    "/data/homebrew/" ZAKURO_PS5_TITLE_ID "/zakuro-ps5-log.txt",
    "/download0/zakuro-ps5-log.txt",
    "/data/zakuro-ps5-" ZAKURO_PS5_TITLE_ID "-log.txt",
};

static int log_to(const char *path, const char *message, int flags)
{
    int fd = open(path, O_WRONLY | O_CREAT | flags, 0666);
    if (fd < 0) return 0;
    int written = write(fd, message, strlen(message)) >= 0;
    (void)write(fd, "\n", 1);
    (void)fsync(fd);
    close(fd);
    return written;
}

void zakuro_ps5_log(const char *message)
{
    for (size_t i = 0; i < sizeof log_paths / sizeof log_paths[0]; ++i)
        if (log_to(log_paths[i], message, O_APPEND)) return;
}

/* the step to stop after, from zakuro-step.txt in the app folder: 1 the log only, 2 the emulator started,
 * 3 the graphics driver started, anything else (or no file) the whole game */
static int read_step(void)
{
    FILE *file = fopen(APP "/zakuro-step.txt", "r");
    int step = 0;
    if (file) { if (fscanf(file, "%d", &step) != 1) step = 0; fclose(file); }
    return step;
}

/* ---- the Vulkan driver (PS5_Vulkan's RADV), linked in at the final link ---- */

typedef void (*vk_void_function)(void);
/* weak: a build w/o the driver (PS5_Vulkan's RADV) still links, and says "no Vulkan driver" */
extern vk_void_function vk_icdGetInstanceProcAddr(void *instance, const char *name) __attribute__((weak));
void *zakuro_ps5_vulkan_resolver(void) { return (void *)vk_icdGetInstanceProcAddr; }

/* ---- DualSense ---- */

int sceUserServiceInitialize(const void *parameters);
int sceUserServiceGetInitialUser(int32_t *user);
int scePadInit(void);
int scePadOpen(int32_t user, int32_t type, int32_t index, const void *parameters);
int scePadGetHandle(int32_t user, int32_t type, int32_t index);
int scePadRead(int32_t handle, void *samples, int32_t capacity);
int scePadClose(int32_t handle);
int scePadSetMotionSensorState(int32_t handle, _Bool enable);

/* the console's pad sample layout */
struct pad_sample {
    uint32_t buttons;
    uint8_t lx, ly, rx, ry, l2, r2;
    uint8_t padding[2];
    float orientation[4];
    float acceleration[3];
    float angular_velocity[3];
    uint8_t touch[24];
    int32_t connected;
    uint8_t trailing[40];
};
_Static_assert(sizeof(struct pad_sample) == 120, "pad sample size");
_Static_assert(offsetof(struct pad_sample, connected) == 0x4c, "pad connected offset");
_Static_assert(offsetof(struct pad_sample, angular_velocity) == 0x28, "pad gyroscope offset");

/* what Rust reads: ps5.rs's Sample */
struct zakuro_pad {
    uint32_t buttons;
    uint8_t lx, ly, rx, ry, l2, r2;
    float gyro[3];
    uint16_t touch_x, touch_y;
    uint8_t touches;
};

int32_t zakuro_ps5_pad_open(void)
{
    int32_t user;
    (void)sceUserServiceInitialize(NULL);
    if (sceUserServiceGetInitialUser(&user) < 0 || scePadInit() < 0) return -1;
    int32_t handle = scePadOpen(user, 0, 0, NULL);
    if (handle < 0) handle = scePadGetHandle(user, 0, 0);
    if (handle >= 0) (void)scePadSetMotionSensorState(handle, 1);
    return handle;
}

void zakuro_ps5_pad_poll(int32_t handle, struct zakuro_pad *input)
{
    struct pad_sample samples[8];
    int count = scePadRead(handle, samples, 8);
    if (count == 0) return;     /* nothing new: keep the last state */
    if (count > 0 && count <= 8) {
        const struct pad_sample *s = &samples[count - 1];
        if (s->connected && !(s->buttons & 0x80000000u)) {
            *input = (struct zakuro_pad){
                s->buttons, s->lx, s->ly, s->rx, s->ry, s->l2, s->r2,
                { s->angular_velocity[0], s->angular_velocity[1], s->angular_velocity[2] },
                (uint16_t)(s->touch[8] | s->touch[9] << 8), (uint16_t)(s->touch[10] | s->touch[11] << 8),
                s->touch[0] };
            return;
        }
    }
    *input = (struct zakuro_pad){ 0, 128, 128, 128, 128, 0, 0, { 0, 0, 0 }, 0, 0, 0 };
}

void zakuro_ps5_pad_close(int32_t handle) { (void)scePadClose(handle); }

/* ---- the DualSense's own features: rumble, the light bar, the adaptive triggers ---- */

int scePadSetVibration(int32_t handle, const void *param);
int scePadSetLightBar(int32_t handle, const void *param);
int scePadSetTriggerEffect(int32_t handle, const void *param);

/* Off for now (2026-12-14): the PS5 went down once gameplay started with a real DualSense, and Remote Play,
 * where these were tested, never calls through to a controller. Rumble, the light bar and the adaptive triggers
 * return 0 without touching the pad until each is checked on a real controller. */
#define ZAKURO_DUALSENSE_EFFECTS 0

/* what the older ports call: still nothing, they have no setting for it */
int zakuro_ps5_pad_rumble(int32_t handle, uint8_t large, uint8_t small)
{
    (void)handle; (void)large; (void)small;
    return 0;
}

int scePadSetVibrationMode(int32_t handle, int32_t mode);

/* The two motors alone, and only for a game whose own setting asks for it (off unless the player turns it on).
 * Like the ports that do this on real consoles (RecompStore's Porpoise, sonic-riders-recomp, XPSemu): the pad is
 * put in its compatible mode, 2, once before the first one, and it's only called when the strength changes. */
int zakuro_ps5_pad_motors(int32_t handle, uint8_t large, uint8_t small)
{
    static int32_t ready = -1;
    static uint8_t now[2];
    if (handle < 0) return handle;
    if (ready != handle) {
        if (large == 0 && small == 0) return 0;
        const int mode = scePadSetVibrationMode(handle, 2);
        if (mode < 0) return mode;
        ready = handle;
        now[0] = now[1] = 0;
    }
    if (now[0] == large && now[1] == small) return 0;
    const uint8_t motors[2] = { large, small };
    const int said = scePadSetVibration(handle, motors);
    if (said >= 0) { now[0] = large; now[1] = small; }
    return said;
}

int zakuro_ps5_pad_light(int32_t handle, uint8_t red, uint8_t green, uint8_t blue)
{
    if (!ZAKURO_DUALSENSE_EFFECTS) return 0;
    const uint8_t colour[4] = { red, green, blue, 0 };
    return scePadSetLightBar(handle, colour);
}

/* ScePadTriggerEffectParam: a mask of the triggers to set (L2 1, R2 2), then a command for each, its mode
 * (0 off, 1 feedback, 2 weapon, 3 vibration) and 48 bytes of its settings. Both triggers get the same one. */
struct trigger_command { uint32_t mode; uint8_t padding[4]; uint8_t data[48]; };
struct trigger_effect { uint8_t mask; uint8_t padding[7]; struct trigger_command command[2]; };
_Static_assert(sizeof(struct trigger_effect) == 120, "ScePadTriggerEffectParam is 120 bytes");

int zakuro_ps5_pad_triggers(int32_t handle, uint32_t mode, uint8_t first, uint8_t second, uint8_t third)
{
    if (!ZAKURO_DUALSENSE_EFFECTS) return 0;
    struct trigger_effect effect;
    memset(&effect, 0, sizeof effect);
    effect.mask = 3;
    for (int i = 0; i < 2; i++) {
        effect.command[i].mode = mode;
        effect.command[i].data[0] = first; effect.command[i].data[1] = second; effect.command[i].data[2] = third;
    }
    return scePadSetTriggerEffect(handle, &effect);
}

/* ---- sound: 48 kHz stereo, fed from a queue on a thread of its own ---- */

int sceKernelUsleep(unsigned int microseconds);
int sceAudioOutInit(void);
int sceAudioOutOpen(int user, int type, int index, unsigned length, unsigned sample_rate, unsigned format);
int sceAudioOutOutput(int port, const void *samples);
int sceAudioOutClose(int port);

/* about 60 ms waits before output starts and again after running dry, so a short stall is one gap */
enum { GRAIN = 256, QUEUE = 12288, PRIME = 2880 };
struct stereo { int16_t left, right; };
static struct stereo waiting[QUEUE];
static unsigned head, count_;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_t thread;
static atomic_bool running;
static int port = -1, primed;

static void *audio_worker(void *unused)
{
    (void)unused;
    _Alignas(64) struct stereo grain[GRAIN];
    unsigned failures = 0;
    while (atomic_load(&running)) {
        memset(grain, 0, sizeof grain);
        pthread_mutex_lock(&lock);
        if (!primed && count_ >= PRIME) primed = 1;
        else if (primed && count_ < GRAIN) primed = 0;
        unsigned take = !primed ? 0 : count_ < GRAIN ? count_ : GRAIN;
        for (unsigned i = 0; i < take; i++) { grain[i] = waiting[head]; head = (head + 1) % QUEUE; }
        count_ -= take;
        pthread_mutex_unlock(&lock);
        int result = sceAudioOutOutput(port, grain);
        if (result >= 0) { failures = 0; continue; }
        /* the PS5 takes the port away when its audio devices change (Remote Play joining or leaving, a headset):
         * after a moment of refusals it's opened again, so the sound comes back instead of staying off */
        if (failures++ == 0) {
            char line[96];
            snprintf(line, sizeof line, "sound: the PS5 refused it (%#x), opening it again", (unsigned)result);
            zakuro_ps5_log(line);
        }
        sceKernelUsleep(5000);
        if (failures % 20 == 0) {
            sceAudioOutClose(port);
            port = sceAudioOutOpen(0xff, 0, 0, GRAIN, 48000, 1);
            if (port >= 0) zakuro_ps5_log("sound: open again");
        }
    }
    return NULL;
}

int zakuro_ps5_audio_start(void)
{
    int status = sceAudioOutInit();
    if (status < 0 && (uint32_t)status != 0x8026000eu) return status;   /* already set up is fine */
    port = sceAudioOutOpen(0xff, 0, 0, GRAIN, 48000, 1);
    if (port < 0) return port;
    head = count_ = 0; primed = 0;
    atomic_store(&running, 1);
    status = pthread_create(&thread, NULL, audio_worker, NULL);
    if (status != 0) { atomic_store(&running, 0); sceAudioOutClose(port); port = -1; return -status; }
    return 0;
}

void zakuro_ps5_audio_push(const struct stereo *samples, size_t count)
{
    if (count > QUEUE) { samples += count - QUEUE; count = QUEUE; }
    pthread_mutex_lock(&lock);
    if (count_ + count > QUEUE) {       /* too much waiting: the oldest goes */
        unsigned drop = count_ + (unsigned)count - QUEUE;
        head = (head + drop) % QUEUE; count_ -= drop;
    }
    unsigned tail = (head + count_) % QUEUE;
    for (size_t i = 0; i < count; i++) { waiting[tail] = samples[i]; tail = (tail + 1) % QUEUE; }
    count_ += (unsigned)count;
    pthread_mutex_unlock(&lock);
}

unsigned zakuro_ps5_audio_queued(void)
{
    pthread_mutex_lock(&lock);
    unsigned n = count_;
    pthread_mutex_unlock(&lock);
    return n;
}

void zakuro_ps5_audio_stop(void)
{
    if (port < 0) return;
    atomic_store(&running, 0);
    pthread_join(thread, NULL);
    sceAudioOutClose(port);
    port = -1;
}

/* ---- start and finish ---- */

int sceSystemServiceHideSplashScreen(void);
int sceSystemServiceLoadExec(const char *path, const char *const *argv);

/* back to the home screen when main returns */
void catchReturnFromMain(int status)
{
    char line[64];
    snprintf(line, sizeof line, "finished with %d", status);
    zakuro_ps5_log(line);
    (void)sceSystemServiceLoadExec("exit", NULL);
    for (;;) sceKernelUsleep(100000);
}

static int ends_with(const char *name, const char *ending)
{
    size_t n = strlen(name), e = strlen(ending);
    return n >= e && strcasecmp(name + n - e, ending) == 0;
}

/* the player's files in the app folder */
static void find_files(char *game, char *update, char *code, size_t size)
{
    game[0] = update[0] = code[0] = 0;
    DIR *folder = opendir(APP);
    if (!folder) return;
    struct dirent *entry;
    while ((entry = readdir(folder)) != NULL) {
        const char *name = entry->d_name;
        char *to = ends_with(name, ".ps5.prx") ? code
                 : strcasecmp(name, "update.cia") == 0 ? update
                 : (ends_with(name, ".3ds") || ends_with(name, ".cci") || ends_with(name, ".cia")) ? game : NULL;
        if (to && !to[0]) snprintf(to, size, APP "/%s", name);
    }
    closedir(folder);
}

/* a message the player sees, in the PS5's own notifications, and in the log */
int sceKernelSendNotificationRequest(int device, void *request, size_t size, int blocking);
static void tell(const char *message)
{
    static struct { char unused[45], message[3075]; } request;
    snprintf(request.message, sizeof request.message, "%s", message);
    sceKernelSendNotificationRequest(0, &request, sizeof request, 0);
    zakuro_ps5_log(message);
}

/* did the game's code file arrive whole? the PC tool ends it with a mark, its length and a checksum. a library cut
 * short or damaged on its way could take the console down, so the PS5's loader never gets to see one */
static int whole(const char *path)
{
    FILE *file = fopen(path, "rb");
    if (!file) return 0;
    uint64_t end[3] = {0}, hash = 0xCBF29CE484222325ULL, left;
    int good = fseeko(file, -(off_t)sizeof end, SEEK_END) == 0 && fread(end, sizeof end, 1, file) == 1
               && end[0] == GAME_FILE_END && (uint64_t)ftello(file) == end[1] + sizeof end && end[1] % 8 == 0;
    static uint64_t words[1 << 17];
    rewind(file);
    for (left = good ? end[1] : 0; left;) {
        size_t n = left < sizeof words ? left : sizeof words;
        if (fread(words, 1, n, file) != n) { good = 0; break; }
        for (size_t i = 0; i < n / 8; ++i) { hash = (hash ^ words[i]) * 0x100000001B3ULL; hash ^= hash >> 32; }
        left -= n;
    }
    fclose(file);
    return good && hash == end[2];
}

int sceKernelLoadStartModule(const char *path, size_t size, const void *argument, uint32_t flags, void *option, int *result);

/* the game's code in its own file (05-game-module.sh): loaded as a library, which fills in from_file */
static int load_game_code(const char *path)
{
    char line[200];
    int result = 0;
    from_file.magic = GAME_CODE_MAGIC;
    zakuro_ps5_log("loading the game's code from its own file");
    int module = sceKernelLoadStartModule(path, sizeof from_file, &from_file, 0, NULL, &result);
    snprintf(line, sizeof line, "the game's code file: module %#x, start %#x, %s, %u functions", (unsigned)module,
             (unsigned)result, from_file.magic == GAME_CODE_GIVEN ? "filled in" : "NOT filled in", from_file.entry_count);
    zakuro_ps5_log(line);
    return from_file.magic == GAME_CODE_GIVEN;
}

int main(void)
{
    for (size_t i = 0; i < sizeof log_paths / sizeof log_paths[0]; ++i) log_to(log_paths[i], "", O_TRUNC);
    zakuro_ps5_log("Zakuro PS5, " ZAKURO_PS5_TITLE_ID ", main reached");
    if (freopen(APP "/zakuro-ps5-stderr.txt", "w", stderr)) setvbuf(stderr, NULL, _IOLBF, 0);
    int step = read_step();
    char line[64];
    snprintf(line, sizeof line, "step %d (0 = the whole game)", step);
    zakuro_ps5_log(line);
    if (step == 1) { zakuro_ps5_log("step 1 done: stopping before anything else"); return 0; }
    char number[16];
    snprintf(number, sizeof number, "%d", step);
    setenv("ZAKURO_PS5_STEP", number, 1);
    char game[1024], update[1024], code[1024];
    find_files(game, update, code, sizeof game);
    if (!game[0]) { zakuro_ps5_log("no game"); tell("No game found. Put your own decrypted 3DS game (.cia, .3ds or .cci) in this app's folder."); return 1; }
    if (recomp_abi) zakuro_ps5_log("the game's code is built into the app");
    else {
        if (!code[0]) { tell("The PS5 game file (.ps5.prx) is missing. Make it on your PC with Make-PS5-game-file.exe, then copy it to this app's folder."); return 1; }
        if (!whole(code)) { tell("The PS5 game file (.ps5.prx) is damaged or didn't copy fully. Copy it again, or make a new one on your PC."); return 1; }
        if (!load_game_code(code)) { tell("The PS5 couldn't use the PS5 game file (.ps5.prx). Make a new one with this version's Make-PS5-game-file.exe."); return 1; }
        code[0] = 0;
    }
    const char *data = APP "/zakuro-data";
    if (mkdir(data, 0777) != 0 && errno != EEXIST) {
        char why[160];
        snprintf(why, sizeof why, "the app folder can't be written (%s), saves go to /download0", strerror(errno));
        zakuro_ps5_log(why);
        data = "/download0/zakuro-data";
        if (mkdir(data, 0777) != 0 && errno != EEXIST) { zakuro_ps5_log(strerror(errno)); return 1; }
    }
    zakuro_ps5_log("starting the emulator");
    (void)sceSystemServiceHideSplashScreen();
    return zakuro_ps5_main(game, update[0] ? update : NULL, code[0] ? code : NULL, data);
}

/* Rust's std names these for starting other programs, which nothing here does; the PS5's libc has neither. */
int setgid(unsigned int gid) { (void)gid; errno = ENOSYS; return -1; }
int pipe2(int fds[2], int flags) { (void)fds; (void)flags; errno = ENOSYS; return -1; }
int posix_spawn_file_actions_addchdir_np(void *actions, const char *path) { (void)actions; (void)path; return ENOSYS; }
int posix_spawn_file_actions_addchdir(void *actions, const char *path) { (void)actions; (void)path; return ENOSYS; }
