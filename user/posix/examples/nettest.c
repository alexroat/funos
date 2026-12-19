#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <unistd.h>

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
    if (sent != (ssize_t)(sizeof(request) - 1)) {
        write(2, error_send, sizeof(error_send) - 1);
        close(fd);
        return 1;
    }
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
    return 0;
}
