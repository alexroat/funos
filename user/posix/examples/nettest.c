#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <unistd.h>
#include <string.h>
#include <signal.h>
#include <errno.h>

static volatile int sigpipe_seen = 0;

static void sigpipe_handler(int signum) {
    if (signum == SIGPIPE) {
        sigpipe_seen = 1;
    }
}

int main(void) {
    const char request[] = "ping\n";
    const char error_socket[] = "capax-nettest: socket failed\n";
    const char error_connect[] = "capax-nettest: connect failed\n";
    const char error_send[] = "capax-nettest: send failed\n";
    const char error_recv[] = "capax-nettest: recv failed\n";
    const char reply_prefix[] = "capax-nettest: reply ";

    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) {
        write(2, error_socket, sizeof(error_socket) - 1);
        return 1;
    }
    struct sockaddr_in address;
    for (unsigned int i = 0; i < sizeof(address); i++) {
        ((unsigned char *)&address)[i] = 0;
    }
    address.sin_family = AF_INET;
    address.sin_port = htons(18080);
    address.sin_addr.s_addr = inet_addr("10.0.2.2");
    if (connect(fd, (const struct sockaddr *)&address, sizeof(address)) != 0) {
        write(2, error_connect, sizeof(error_connect) - 1);
        close(fd);
        return 1;
    }
    ssize_t sent = send(fd, request, sizeof(request) - 1, 0);
    if (sent != (ssize_t)(sizeof(request) - 1) || shutdown(fd, SHUT_WR) != 0) {
        write(2, error_send, sizeof(error_send) - 1);
        close(fd);
        return 1;
    }
    if (signal(SIGPIPE, sigpipe_handler) == SIG_ERR) {
        close(fd);
        return 1;
    }
    errno = 0;
    if (send(fd, "x", 1, 0) != -1 || errno != EPIPE) {
        write(2, "capax-nettest: sigpipe send failed\n", 33);
        close(fd);
        return 1;
    }
    while (sigpipe_seen == 0) {
        usleep(1000);
    }
    write(1, "capax-nettest: sigpipe\n", 23);
    sigpipe_seen = 0;
    errno = 0;
    if (send(fd, "x", 1, MSG_NOSIGNAL) != -1 || errno != EPIPE) {
        close(fd);
        return 1;
    }
    usleep(10000);
    if (sigpipe_seen != 0) {
        close(fd);
        return 1;
    }
    const char nosignal[] = "capax-nettest: nosignal\n";
    write(1, nosignal, sizeof(nosignal) - 1);
    char buffer[64];
    ssize_t received = recv(fd, buffer, sizeof(buffer) - 1, 0);
    if (received < 0) {
        write(2, error_recv, sizeof(error_recv) - 1);
        close(fd);
        return 1;
    }
    write(1, reply_prefix, sizeof(reply_prefix) - 1);
    write(1, buffer, (size_t)received);
    write(1, "\n", 1);
    close(fd);

    const char udp_socket_error[] = "capax-udptest: socket failed\n";
    const char udp_bind_error[] = "capax-udptest: bind failed\n";
    const char udp_send_error[] = "capax-udptest: sendto failed\n";
    const char udp_recv_error[] = "capax-udptest: recvfrom failed\n";
    const char udp_request[] = "capax-udp";
    const char udp_prefix[] = "capax-udptest: reply ";
    int udp_fd = socket(AF_INET, SOCK_DGRAM, 0);
    if (udp_fd < 0) {
        write(2, udp_socket_error, sizeof(udp_socket_error) - 1);
        return 1;
    }
    struct sockaddr_in local;
    for (unsigned int i = 0; i < sizeof(local); i++) {
        ((unsigned char *)&local)[i] = 0;
    }
    local.sin_family = AF_INET;
    local.sin_port = htons(19001);
    local.sin_addr.s_addr = htonl(INADDR_ANY);
    if (bind(udp_fd, (const struct sockaddr *)&local, sizeof(local)) != 0) {
        write(2, udp_bind_error, sizeof(udp_bind_error) - 1);
        close(udp_fd);
        return 1;
    }
    struct sockaddr_in udp_address;
    for (unsigned int i = 0; i < sizeof(udp_address); i++) {
        ((unsigned char *)&udp_address)[i] = 0;
    }
    udp_address.sin_family = AF_INET;
    udp_address.sin_port = htons(19000);
    udp_address.sin_addr.s_addr = inet_addr("10.0.2.2");
    ssize_t udp_sent = sendto(udp_fd, udp_request, sizeof(udp_request) - 1, 0,
                              (const struct sockaddr *)&udp_address,
                              sizeof(udp_address));
    if (udp_sent != (ssize_t)(sizeof(udp_request) - 1)) {
        write(2, udp_send_error, sizeof(udp_send_error) - 1);
        close(udp_fd);
        return 1;
    }
    char udp_buffer[64];
    struct sockaddr_in from;
    socklen_t from_length = sizeof(from);
    ssize_t udp_received = recvfrom(udp_fd, udp_buffer, sizeof(udp_buffer) - 1,
                                    0, (struct sockaddr *)&from, &from_length);
    close(udp_fd);
    if (udp_received < 0 ||
        strncmp(udp_buffer, udp_request, sizeof(udp_request) - 1) != 0 ||
        ntohs(from.sin_port) != 19000) {
        write(2, udp_recv_error, sizeof(udp_recv_error) - 1);
        return 1;
    }
    write(1, udp_prefix, sizeof(udp_prefix) - 1);
    write(1, udp_buffer, (size_t)udp_received);
    write(1, "\n", 1);
    return 0;
}
