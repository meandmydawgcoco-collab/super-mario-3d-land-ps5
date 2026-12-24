/* menu_link: a payload for the ELF loader (port 9021) that talks to a running Zakuro PS5 port.
 * The port listens on 127.0.0.1:9077 for one-line text commands; this sends one and shows the answer
 * as a PS5 notification. No memory addresses, no ps5debug: the game is our own program.
 *   menu_link.elf hello                      -> "PPSA93160 0.1.0" (which game, which build)
 *   menu_link.elf set cheat.infinite_hp 1
 *   menu_link.elf menu open
 * Without words it sends "hello". */
#include <arpa/inet.h>
#include <netinet/in.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

#define MENU_PORT 9077

typedef struct { char unused[45]; char message[3075]; } notify_request_t;
int sceKernelSendNotificationRequest(int device, notify_request_t *req, size_t size, int blocking);

static void notify(const char *text)
{
    notify_request_t req;
    memset(&req, 0, sizeof req);
    strncpy(req.message, text, sizeof req.message - 1);
    sceKernelSendNotificationRequest(0, &req, sizeof req, 0);
    printf("%s\n", text);
}

int main(int argc, char **argv)
{
    char line[512] = "", answer[512] = "", say[600];
    for (int i = 1; i < argc; i++) {
        if (i > 1) strncat(line, " ", sizeof line - strlen(line) - 1);
        strncat(line, argv[i], sizeof line - strlen(line) - 1);
    }
    if (!line[0]) strcpy(line, "hello");
    strncat(line, "\n", sizeof line - strlen(line) - 1);

    int s = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in to = { 0 };
    to.sin_family = AF_INET;
    to.sin_port = htons(MENU_PORT);
    to.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (s < 0 || connect(s, (struct sockaddr *)&to, sizeof to) != 0) {
        notify("Menu link: the game isn't running (nothing on port 9077).");
        if (s >= 0) close(s);
        return 1;
    }
    send(s, line, strlen(line), 0);
    ssize_t got = recv(s, answer, sizeof answer - 1, 0);
    close(s);
    if (got <= 0) { notify("Menu link: the game didn't answer."); return 1; }
    answer[got] = 0;
    answer[strcspn(answer, "\r\n")] = 0;
    snprintf(say, sizeof say, "Menu link: %s", answer);
    notify(say);
    return 0;
}
