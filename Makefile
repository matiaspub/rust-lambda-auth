SHELL := /bin/bash
ENV_FILE := .env
DOCKER := docker
DC := docker compose

ZIP_FILE := lambda.zip
LAMBDA_FUNCTION ?= lambda-auth-fn

include $(ENV_FILE)

.PHONY: help
help:
	@echo "Targets:"
	@echo "  up            - run DB, apply migrations, seeds, run Lambda"
	@echo "  down          - stop and remove containers"
	@echo "  build-image   - build Docker-image Lambda"
	@echo "  invoke        - local call Lambda through the RIE"
	@echo "  logs          - lambda container logs"
	@echo "  build     - build the Linux binary in a Docker builder stage and extract it to ./build"
	@echo "  zip   - produce $(ZIP_FILE) containing the Lambda bootstrap binary (ready to upload)"

.PHONY: up
up: build-image
	$(DC) up -d db
	$(DC) up -d lambda
	@echo "Lambda is up: curl -s http://localhost:9000/2015-03-31/functions/function/invocations -d @fixtures/local_event.json | jq"

.PHONY: down
down:
	$(DC) down -v

.PHONY: build-image
build-image:
	$(DOCKER) build -t lambda-auth:latest .

.PHONY: invoke
invoke:
	curl -s http://localhost:9000/2015-03-31/functions/function/invocations \
	 -H "Content-Type: application/json" \
	 -d @fixtures/local_event.json | jq

.PHONY: logs
logs:
	$(DC) logs -f lambda

.PHONY: build-bin
build-bin:
	# Build the builder stage and extract the Linux binary into ./build
	$(DOCKER) build --target builder -t lambda-auth:builder .
	@mkdir -p build
	@CONTAINER=$$($(DOCKER) create lambda-auth:builder) ; \
	 $(DOCKER) cp $$CONTAINER:/app/target/release/lambda-auth build/bootstrap ; \
	 $(DOCKER) rm $$CONTAINER ; \
	 chmod +x build/bootstrap
	@echo "Binary extracted to build/bootstrap"

.PHONY: package-zip
package-zip: build-bin
	# Create a zip containing only the bootstrap binary at the root (Lambda provided runtime expects this)
	@rm -f $(ZIP_FILE)
	cd build && zip -j ../$(ZIP_FILE) bootstrap
	@echo "Created $(ZIP_FILE)"

.PHONY: build-and-zip
build-and-zip: build-bin package-zip
